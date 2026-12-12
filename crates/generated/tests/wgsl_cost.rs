//! Static operation counts of the WGSL, with naga: the generated WESL modules (src/*.wesl, plain
//! WGSL) and the hand copies of the original WGSL (tests/*_original.wgsl), by the same counter, and
//! the comparison of the kernels the GPU test compares (tests/gpu.rs). Written by hand. Only with
//! `--features wgsl-cost`; check.sh (step naga) runs it.
//!
//! `wgsl_cost_json` writes the JSON to the path in WGSL_COST_OUT if it is set, and otherwise fails
//! if crates/generated/wgsl-cost.json differs from it.
#![cfg(feature = "wgsl-cost")]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use naga::{BinaryOperator, Expression, Handle, Module, ScalarKind, Statement, TypeInner, UnaryOperator};

/// Counts of one function: operation kind -> static occurrences, and callee -> call sites.
#[derive(Default, Clone)]
struct Counts {
    ops: BTreeMap<String, u64>,
    calls: BTreeMap<String, u64>,
}

impl Counts {
    /// Expressions counted (each occurrence once).
    fn expressions(&self) -> u64 {
        self.ops.values().sum()
    }

    /// Lanes: each occurrence times the number of components of the type the kind is named by
    /// (`vec3<f32>.mul` counts 3).
    fn lanes(&self) -> u64 {
        self.ops.iter().map(|(k, n)| n * components(k)).sum()
    }

    fn add(&mut self, other: &Counts) {
        for (k, n) in &other.ops {
            *self.ops.entry(k.clone()).or_default() += n;
        }
        for (k, n) in &other.calls {
            *self.calls.entry(k.clone()).or_default() += n;
        }
    }
}

fn components(kind: &str) -> u64 {
    match kind.get(..4) {
        Some("vec2") => 2,
        Some("vec3") => 3,
        Some("vec4") => 4,
        _ => 1,
    }
}

fn scalar_name(kind: ScalarKind, width: u8) -> String {
    let k = match kind {
        ScalarKind::Float => "f",
        ScalarKind::Uint => "u",
        ScalarKind::Sint => "i",
        ScalarKind::Bool => return "bool".into(),
        ScalarKind::AbstractInt => "abstract_i",
        ScalarKind::AbstractFloat => "abstract_f",
    };
    format!("{k}{}", u32::from(width) * 8)
}

fn type_name(inner: &TypeInner) -> String {
    match inner {
        TypeInner::Scalar(s) => scalar_name(s.kind, s.width),
        TypeInner::Vector { size, scalar } => format!("vec{}<{}>", *size as u8, scalar_name(scalar.kind, scalar.width)),
        other => panic!("operation on an unexpected type {other:?}"),
    }
}

fn binary_name(op: BinaryOperator) -> (&'static str, bool) {
    use BinaryOperator as B;
    match op {
        B::Add => ("add", false),
        B::Subtract => ("sub", false),
        B::Multiply => ("mul", false),
        B::Divide => ("div", false),
        B::Modulo => ("rem", false),
        B::Equal => ("eq", true),
        B::NotEqual => ("ne", true),
        B::Less => ("lt", true),
        B::LessEqual => ("le", true),
        B::Greater => ("gt", true),
        B::GreaterEqual => ("ge", true),
        B::And => ("and", false),
        B::ExclusiveOr => ("xor", false),
        B::InclusiveOr => ("or", false),
        B::LogicalAnd => ("logical_and", false),
        B::LogicalOr => ("logical_or", false),
        B::ShiftLeft => ("shl", false),
        B::ShiftRight => ("shr", false),
    }
}

/// Parses and validates `source`, and counts every function of it.
fn count_module(source: &str) -> BTreeMap<String, Counts> {
    let module = naga::front::wgsl::parse_str(source).unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
    let info = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all())
        .validate(&module)
        .unwrap_or_else(|e| panic!("{e:?}"));
    let mut out = BTreeMap::new();
    for (h, f) in module.functions.iter() {
        let fi = &info[h];
        let ty = |e: Handle<Expression>| type_name(fi[e].ty.inner_with(&module.types));
        let mut c = Counts::default();
        for (e, expr) in f.expressions.iter() {
            let key = match *expr {
                Expression::Binary { op, left, .. } => {
                    let (name, comparison) = binary_name(op);
                    Some(format!("{}.{name}", if comparison { ty(left) } else { ty(e) }))
                }
                Expression::Unary { op, .. } => Some(format!(
                    "{}.{}",
                    ty(e),
                    match op {
                        UnaryOperator::Negate => "neg",
                        UnaryOperator::LogicalNot => "not",
                        UnaryOperator::BitwiseNot => "bitwise_not",
                    }
                )),
                Expression::Select { .. } => Some(format!("{}.select", ty(e))),
                Expression::Math { fun, arg, .. } => Some(format!("{}.{}", ty(arg), format!("{fun:?}").to_lowercase())),
                Expression::Relational { fun, argument } => {
                    Some(format!("{}.{}", ty(argument), format!("{fun:?}").to_lowercase()))
                }
                Expression::As { expr, convert, .. } => {
                    Some(format!("{}.{}_{}", ty(e), if convert.is_some() { "from" } else { "bitcast_from" }, ty(expr)))
                }
                _ => None,
            };
            if let Some(k) = key {
                *c.ops.entry(k).or_default() += 1;
            }
        }
        calls(&module, &f.body, &mut c.calls);
        out.insert(f.name.clone().expect("named function"), c);
    }
    out
}

fn calls(module: &Module, block: &naga::Block, out: &mut BTreeMap<String, u64>) {
    for s in block.iter() {
        match s {
            Statement::Call { function, .. } => {
                *out.entry(module.functions[*function].name.clone().expect("named function")).or_default() += 1;
            }
            Statement::Block(b) => calls(module, b, out),
            Statement::If { accept, reject, .. } => {
                calls(module, accept, out);
                calls(module, reject, out);
            }
            Statement::Switch { cases, .. } => cases.iter().for_each(|c| calls(module, &c.body, out)),
            Statement::Loop { body, continuing, .. } => {
                calls(module, body, out);
                calls(module, continuing, out);
            }
            _ => {}
        }
    }
}

/// The roots and every function they call, directly or not, each once.
fn closure(funcs: &BTreeMap<String, Counts>, roots: &[&str]) -> BTreeSet<String> {
    let mut seen = BTreeSet::new();
    let mut todo: Vec<String> = roots.iter().map(|r| r.to_string()).collect();
    while let Some(f) = todo.pop() {
        let c = funcs.get(&f).unwrap_or_else(|| panic!("no function {f}"));
        if seen.insert(f) {
            todo.extend(c.calls.keys().cloned());
        }
    }
    seen
}

/// The original cube root of the colour kernel `cbrt` is an expression of tests/gpu.rs, not a
/// function; this wraps it into one (`wgsl_cost_json` checks that gpu.rs has the same text).
const CBRT_ORIGINAL_EXPR: &str = "pow(max(vec3(x), vec3(0.0)), vec3(1.0 / 3.0)).x";
/// The generated paint parts composed with the GPU's `pow` and `sin`: `MARKS_PAINT_WGSL` of
/// tests/gpu.rs, wrapped into a function (`wgsl_cost_json` checks that gpu.rs has the same text).
const PAINT_COMPOSE_EXPR: &str = "cv_stroke_paint_compose(a0, cv_stroke_paint_along(a1), a2, a4, a5, a7, pow(cv_stroke_paint_along(a1), cv_stroke_paint_exponent(a2)), sin(cv_stroke_paint_phase(a3, a5, a6)), cv_stroke_paint_start_heap(cv_stroke_paint_along(a1)), cv_stroke_paint_end_heap(cv_stroke_paint_along(a1), a2))";

fn marks_original() -> String {
    format!(
        "{}\n{}\n{}",
        include_str!("brush_original.wgsl"),
        include_str!("color_original.wgsl"),
        include_str!("marks_original.wgsl")
    )
}

/// The modules: (side, name, source path, source).
fn modules() -> Vec<(&'static str, &'static str, &'static str, String)> {
    vec![
        ("original", "sumi", "tests/sumi_original.wgsl", include_str!("sumi_original.wgsl").to_string()),
        (
            "original",
            "color",
            "tests/color_original.wgsl, and cbrt_kernel (the cube root of the cbrt kernel of tests/gpu.rs)",
            format!("{}\nfn cbrt_kernel(x: f32) -> f32 {{\n    return {CBRT_ORIGINAL_EXPR};\n}}\n", include_str!("color_original.wgsl")),
        ),
        ("original", "brush", "tests/brush_original.wgsl", include_str!("brush_original.wgsl").to_string()),
        ("original", "marks", "tests/brush_original.wgsl, tests/color_original.wgsl, tests/marks_original.wgsl", marks_original()),
        ("original", "print", "tests/print_original.wgsl", include_str!("print_original.wgsl").to_string()),
        (
            "original",
            "pond",
            "tests/color_original.wgsl, tests/pond_original.wgsl",
            format!("{}\n{}", include_str!("color_original.wgsl"), include_str!("pond_original.wgsl")),
        ),
        ("original", "pigment", "tests/pigment_original.wgsl", include_str!("pigment_original.wgsl").to_string()),
        ("generated", "rng", "src/rng.wesl", include_str!("../src/rng.wesl").to_string()),
        ("generated", "sky", "src/sky.wesl", include_str!("../src/sky.wesl").to_string()),
        ("generated", "water", "src/water.wesl", include_str!("../src/water.wesl").to_string()),
        ("generated", "sumi", "src/sumi.wesl", include_str!("../src/sumi.wesl").to_string()),
        ("generated", "color", "src/color.wesl", include_str!("../src/color.wesl").to_string()),
        ("generated", "brush", "src/brush.wesl", include_str!("../src/brush.wesl").to_string()),
        ("generated", "grading", "src/grading.wesl", include_str!("../src/grading.wesl").to_string()),
        ("generated", "print", "src/print.wesl", include_str!("../src/print.wesl").to_string()),
        ("generated", "pond", "src/pond.wesl", include_str!("../src/pond.wesl").to_string()),
        ("generated", "pigment", "src/pigment.wesl", include_str!("../src/pigment.wesl").to_string()),
        (
            "generated",
            "marks",
            "src/marks.wesl, and paint_gpu_builtins (MARKS_PAINT_WGSL of tests/gpu.rs)",
            format!(
                "{}\nfn paint_gpu_builtins(a0: f32, a1: f32, a2: f32, a3: f32, a4: f32, a5: f32, a6: f32, a7: f32) -> f32 {{\n    return {PAINT_COMPOSE_EXPR};\n}}\n",
                include_str!("../src/marks.wesl")
            ),
        ),
    ]
}

/// The kernels of tests/gpu.rs that run a generated module and the original on the same inputs:
/// (kernel, module, generated functions it calls, original functions it calls).
const PAIRS: [(&str, &str, &[&str], &[&str]); 15] = [
    ("sumi ink (ENTRY_SUMI / ENTRY_SUMI_ORIGINAL)", "sumi", &["sumi_ink_r", "sumi_ink_g", "sumi_ink_b"], &["original_ink"]),
    ("colour rgb (COLOR_RGB)", "color", &["oklab_l", "oklab_a", "oklab_b", "luma"], &["oklab", "luma"]),
    ("colour lab (COLOR_LAB)", "color", &["from_oklab_r", "from_oklab_g", "from_oklab_b"], &["from_oklab"]),
    ("colour p (COLOR_P)", "color", &["hash21", "value_noise"], &["hash21", "value_noise"]),
    ("colour cbrt (COLOR_CBRT)", "color", &["oklab_cbrt"], &["cbrt_kernel"]),
    ("brush stroke (BRUSH_ENTRY)", "brush", &["cv_stroke_lift", "cv_stroke_width"], &["cv_stroke_lift", "cv_stroke_width"]),
    ("marks bend", "marks", &["cv_stroke_bend"], &["cv_stroke_bend"]),
    ("marks split", "marks", &["cv_stroke_split"], &["cv_stroke_split"]),
    ("marks outline", "marks", &["cv_stroke_outline"], &["cv_stroke_outline"]),
    ("marks paint (paint_gpu_builtins)", "marks", &["paint_gpu_builtins"], &["cv_stroke_paint"]),
    ("print steps (PRINT_ENTRY)", "print", &["print_steps"], &["print_steps"]),
    ("pond reflection (POND_BODY / POND_BODY_ORIGINAL)", "pond", &["envelope_pond_r", "envelope_pond_g", "envelope_pond_b"], &["envelope_pond"]),
    ("pigment km (PIGMENT_KM / PIGMENT_KM_ORIGINAL)", "pigment", &["pg_km_r", "pg_km_g", "pg_km_b"], &["pg_km"]),
    ("pigment ks (PIGMENT_KS / PIGMENT_KS_ORIGINAL)", "pigment", &["pg_ks"], &["pg_ks"]),
    ("pigment body (PIGMENT_BODY / PIGMENT_BODY_ORIGINAL)", "pigment", &["pg_body"], &["pg_body"]),
];

const NOTE: &str = "static count of naga 30.0.2 IR expressions per function, the same counter on the generated WESL (plain WGSL) and on the hand copies of the original WGSL, not a benchmark. Counted: binary operators (arithmetic, bitwise, shifts, comparisons, named by the operand type for comparisons and by the result type otherwise), unary operators, select, math built-ins (named by the type of their first argument), relational built-ins and conversions/bitcasts (as); each occurrence in the function body once, loops not expanded; calls are listed separately and are not operations. Not counted: literals, constants, composes, splats, swizzles, accesses, loads and stores, control flow. lanes weights each occurrence by the number of components of the type it is named by (vec3<f32>.mul counts 3; dot and length count the components of their argument, not their multiplications and additions). naga's frontend folds an operation whose operands are all constant expressions (literals, const declarations and built-ins of them) before it reaches the IR, on both sides alike: 2.0 * 3.0, 1.0 / 3.0 and log(K / K) with const K are one literal and are not counted; a let binding is not a constant expression, so (1.0 - e) with let e = 0.6 is counted (the generated code binds some literals with let, e.g. let e06: f32 = 0.6, and the arithmetic on them is counted where a driver may fold it). A pair totals the functions a kernel of tests/gpu.rs calls and every function they call, each once. A built-in counts as one operation however the driver implements it, so a kernel whose original calls pow, exp or dot where the generated code spells the same function out in arithmetic (evidentc's exp program, the cube root, clamp as two selects) shows a large ratio for that reason (generated_more and original_more show which kinds). Says nothing about the driver's compiler, scheduling, memory, registers or speed (bash check.sh speed measures speed)";

fn json_map(m: &BTreeMap<String, u64>) -> String {
    let items: Vec<String> = m.iter().map(|(k, v)| format!("\"{k}\": {v}")).collect();
    format!("{{{}}}", items.join(", "))
}

fn json_list(v: impl IntoIterator<Item = String>) -> String {
    let items: Vec<String> = v.into_iter().map(|s| format!("\"{s}\"")).collect();
    format!("[{}]", items.join(", "))
}

fn json_counts(c: &Counts) -> String {
    format!(
        "{{\"static\": {}, \"calls\": {}, \"expressions\": {}, \"lanes\": {}}}",
        json_map(&c.ops),
        json_map(&c.calls),
        c.expressions(),
        c.lanes()
    )
}

fn ratio(g: u64, o: u64) -> String {
    format!("{:.3}", g as f64 / o as f64)
}

/// The whole JSON file.
fn report() -> String {
    let mods = modules();
    let mut counted: BTreeMap<(&str, &str), BTreeMap<String, Counts>> = BTreeMap::new();
    let mut j = String::new();
    writeln!(j, "{{\n  \"note\": \"{NOTE}\",\n  \"modules\": {{").unwrap();
    for (i, (side, name, path, src)) in mods.iter().enumerate() {
        let funcs = count_module(src);
        writeln!(j, "    \"{side}/{name}\": {{\n      \"source\": \"{path}\",\n      \"functions\": {{").unwrap();
        let lines: Vec<String> = funcs.iter().map(|(f, c)| format!("        \"{f}\": {}", json_counts(c))).collect();
        writeln!(j, "{}\n      }}\n    }}{}", lines.join(",\n"), if i + 1 < mods.len() { "," } else { "" }).unwrap();
        counted.insert((side, name), funcs);
    }
    writeln!(j, "  }},\n  \"pairs\": [").unwrap();
    let mut paired: BTreeSet<(&str, &str, String)> = BTreeSet::new();
    for (i, (kernel, module, generated, original)) in PAIRS.iter().enumerate() {
        let mut side_json = Vec::new();
        let mut totals = Vec::new();
        for (side, roots) in [("original", original), ("generated", generated)] {
            let funcs = &counted[&(side, *module)];
            let fs = closure(funcs, roots);
            let mut t = Counts::default();
            for f in &fs {
                t.add(&funcs[f]);
                paired.insert((side, module, f.clone()));
            }
            side_json.push(format!(
                "      \"{side}\": {{\"roots\": {}, \"functions\": {}, \"total\": {}}}",
                json_list(roots.iter().map(|r| r.to_string())),
                json_list(fs.iter().cloned()),
                json_counts(&t)
            ));
            totals.push(t);
        }
        let (o, g) = (&totals[0], &totals[1]);
        // The kinds one side has more of than the other, as "this side > other side".
        let more = |a: &Counts, b: &Counts| -> String {
            let items: Vec<String> = a
                .ops
                .iter()
                .filter(|(k, n)| **n > b.ops.get(*k).copied().unwrap_or(0))
                .map(|(k, n)| format!("\"{k}\": \"{n} > {}\"", b.ops.get(k).copied().unwrap_or(0)))
                .collect();
            items.join(", ")
        };
        writeln!(
            j,
            "    {{\n      \"kernel\": \"{kernel}\",\n      \"module\": \"{module}\",\n{},\n      \"lanes_generated_over_original\": {},\n      \"expressions_generated_over_original\": {},\n      \"generated_more\": {{{}}},\n      \"original_more\": {{{}}}\n    }}{}",
            side_json.join(",\n"),
            ratio(g.lanes(), o.lanes()),
            ratio(g.expressions(), o.expressions()),
            more(g, o),
            more(o, g),
            if i + 1 < PAIRS.len() { "," } else { "" }
        )
        .unwrap();
    }
    // Generated functions in no pair: the modules without an original WGSL, and parts no kernel
    // calls. Original functions in no pair: those the compared kernels do not call.
    let unpaired = |side: &str| -> Vec<String> {
        counted
            .iter()
            .filter(|((s, _), _)| *s == side)
            .flat_map(|((s, m), funcs)| {
                funcs.keys().filter(|f| !paired.contains(&(*s, *m, (*f).clone()))).map(move |f| format!("{m}/{f}")).collect::<Vec<_>>()
            })
            .collect()
    };
    writeln!(
        j,
        "  ],\n  \"unpaired\": {{\n    \"original\": {},\n    \"generated\": {}\n  }}\n}}",
        json_list(unpaired("original")),
        json_list(unpaired("generated"))
    )
    .unwrap();
    j
}

#[test]
fn wgsl_cost_json() {
    let gpu = include_str!("gpu.rs");
    assert!(gpu.contains(&format!("bitcast<u32>({CBRT_ORIGINAL_EXPR})")), "tests/gpu.rs no longer has the cbrt expression");
    assert!(gpu.contains(&format!("\"{PAINT_COMPOSE_EXPR}\"")), "tests/gpu.rs no longer has MARKS_PAINT_WGSL");
    let j = report();
    match std::env::var_os("WGSL_COST_OUT") {
        Some(p) => std::fs::write(p, j).unwrap(),
        None => {
            let committed = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/wgsl-cost.json")).unwrap();
            assert!(j == committed, "wgsl-cost.json differs from the counter's output");
        }
    }
}

/// The counter on a module whose counts are read off the source by hand.
#[test]
fn counts_a_known_module() {
    let f = count_module(
        "fn g(p: vec2<f32>) -> f32 { return dot(p, p); }
         fn f(x: f32, y: u32) -> f32 {
             let a = x * x + x;
             let b = select(a, -a, a < 0.0);
             let v = vec3(a) * vec3(b);
             return g(v.xy) + clamp(b, 0.0, 1.0) + f32(y ^ (y << 3u)) + bitcast<f32>(y);
         }",
    );
    let ops = |n: &str| f[n].ops.iter().map(|(k, v)| (k.as_str(), *v)).collect::<Vec<_>>();
    assert_eq!(ops("g"), [("vec2<f32>.dot", 1)]);
    assert_eq!(
        ops("f"),
        [
            ("f32.add", 4),
            ("f32.bitcast_from_u32", 1),
            ("f32.clamp", 1),
            ("f32.from_u32", 1),
            ("f32.lt", 1),
            ("f32.mul", 1),
            ("f32.neg", 1),
            ("f32.select", 1),
            ("u32.shl", 1),
            ("u32.xor", 1),
            ("vec3<f32>.mul", 1),
        ]
    );
    assert_eq!(f["f"].calls.iter().collect::<Vec<_>>(), [(&"g".to_string(), &1)]);
    assert_eq!((f["f"].expressions(), f["f"].lanes()), (14, 16));
}

/// What the note says about constant folding: an operation whose operands are all constant
/// expressions (literals, `const` declarations, built-ins of them) is folded by naga's frontend and
/// is not counted; a `let` binding is not a constant expression, so an operation on one is
/// counted, as is any operation with a runtime operand.
#[test]
fn naga_folds_constant_operands() {
    let f = count_module(
        "const K = vec3(0.9, 0.8, 0.7);
         fn f(x: f32) -> f32 {
             let e = 0.6;
             return x * ((1.0 - e) + 2.0 * 3.0 + 1.0 / 3.0) + log(K / K).x;
         }
         fn g(x: f32) -> f32 {
             const c = 0.6;
             return x * (1.0 - c);
         }",
    );
    let ops = |n: &str| f[n].ops.iter().map(|(k, v)| (k.as_str(), *v)).collect::<Vec<_>>();
    // (1.0 - e) and the three additions are counted; 2.0 * 3.0, 1.0 / 3.0 and log(K / K) are not.
    assert_eq!(ops("f"), [("f32.add", 3), ("f32.mul", 1), ("f32.sub", 1)]);
    assert_eq!(ops("g"), [("f32.mul", 1)]);
}

/// Mutation check of the counter on an original: one `-` of cv_stroke_bend changed to `+` moves
/// exactly one count from f32.sub to f32.add in that function and nowhere else.
#[test]
fn one_changed_operator_moves_one_count() {
    let src = marks_original();
    let changed = src.replacen("return v - bend * t", "return v + bend * t", 1);
    assert_ne!(src, changed);
    let (a, b) = (count_module(&src), count_module(&changed));
    for (f, ca) in &a {
        let cb = &b[f];
        if f == "cv_stroke_bend" {
            let mut want = ca.ops.clone();
            *want.get_mut("f32.sub").unwrap() -= 1;
            want.retain(|_, n| *n > 0);
            *want.entry("f32.add".into()).or_default() += 1;
            assert_eq!(cb.ops, want);
        } else {
            assert_eq!(cb.ops, ca.ops, "{f}");
        }
    }
}
