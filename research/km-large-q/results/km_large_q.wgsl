
@group(0) @binding(0) var<storage, read> input: array<u32>;
@group(0) @binding(1) var<storage, read_write> output: array<u32>;

fn ca(q: f32) -> f32 { return (1.0 + q) - sqrt(q * q + 2.0 * q); }
fn cc(q: f32) -> f32 { return 1.0 / ((1.0 + q) + sqrt(q * (q + 2.0))); }
fn cd(q: f32) -> f32 { return 1.0 / ((1.0 + q) + sqrt(q) * sqrt(q + 2.0)); }
fn cf(q: f32) -> f32 { let r = 1.0 / q; let u = 2.0 / q; return r / ((1.0 + r) + sqrt(1.0 + u)); }
fn cf2(q: f32) -> f32 { let r = 1.0 / q; return r / ((1.0 + r) + sqrt(1.0 + 2.0 * r)); }
fn cp(q: f32) -> f32 { return 0.5 / (1.0 + q); }
fn cnc(q: f32) -> f32 { return 1.0 / ((1.0 + q) - sqrt(q * (q + 2.0))); }
fn guard(q: f32, y: f32) -> f32 { return select(y, sqrt(q), q < 0.0); }
fn h_if_cf(q: f32, t: f32) -> f32 { if q < t { return cc(q); } else { return cf(q); } }
fn h_sel_cf(q: f32, t: f32) -> f32 { return select(cf(q), cc(q), q < t); }
fn g_if_cf(q: f32, t: f32) -> f32 { if q < 0.0 { return sqrt(q); } return h_if_cf(q, t); }
fn g_sel_cf(q: f32, t: f32) -> f32 { return select(h_sel_cf(q, t), sqrt(q), q < 0.0); }
fn h_if_cf2(q: f32, t: f32) -> f32 { if q < t { return cc(q); } else { return cf2(q); } }
fn h_sel_cf2(q: f32, t: f32) -> f32 { return select(cf2(q), cc(q), q < t); }
fn g_if_cf2(q: f32, t: f32) -> f32 { if q < 0.0 { return sqrt(q); } return h_if_cf2(q, t); }
fn g_sel_cf2(q: f32, t: f32) -> f32 { return select(h_sel_cf2(q, t), sqrt(q), q < 0.0); }
fn h_if_cd(q: f32, t: f32) -> f32 { if q < t { return cc(q); } else { return cd(q); } }
fn h_sel_cd(q: f32, t: f32) -> f32 { return select(cd(q), cc(q), q < t); }
fn g_if_cd(q: f32, t: f32) -> f32 { if q < 0.0 { return sqrt(q); } return h_if_cd(q, t); }
fn g_sel_cd(q: f32, t: f32) -> f32 { return select(h_sel_cd(q, t), sqrt(q), q < 0.0); }
fn h_if_cp(q: f32, t: f32) -> f32 { if q < t { return cc(q); } else { return cp(q); } }
fn h_sel_cp(q: f32, t: f32) -> f32 { return select(cp(q), cc(q), q < t); }
fn g_if_cp(q: f32, t: f32) -> f32 { if q < 0.0 { return sqrt(q); } return h_if_cp(q, t); }
fn g_sel_cp(q: f32, t: f32) -> f32 { return select(h_sel_cp(q, t), sqrt(q), q < 0.0); }
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>) {
let i = gid.y * groups.x * 64u + gid.x;
if i >= arrayLength(&input) { return; }
let q = bitcast<f32>(input[i]);
let o = 126u * i;
output[o + 0u] = bitcast<u32>(ca(q));
output[o + 1u] = bitcast<u32>(cc(q));
output[o + 2u] = bitcast<u32>(cd(q));
output[o + 3u] = bitcast<u32>(cf(q));
output[o + 4u] = bitcast<u32>(cf2(q));
output[o + 5u] = bitcast<u32>(cp(q));
output[o + 6u] = bitcast<u32>(cnc(q));
output[o + 7u] = bitcast<u32>(guard(q, cc(q)));
output[o + 8u] = bitcast<u32>(guard(q, cd(q)));
output[o + 9u] = bitcast<u32>(guard(q, cf(q)));
output[o + 10u] = bitcast<u32>(guard(q, cf2(q)));
output[o + 11u] = bitcast<u32>(guard(q, cp(q)));
output[o + 12u] = bitcast<u32>(h_if_cf(q, bitcast<f32>(1149239296u)));
output[o + 13u] = bitcast<u32>(h_sel_cf(q, bitcast<f32>(1149239296u)));
output[o + 14u] = bitcast<u32>(g_if_cf(q, bitcast<f32>(1149239296u)));
output[o + 15u] = bitcast<u32>(g_sel_cf(q, bitcast<f32>(1149239296u)));
output[o + 16u] = bitcast<u32>(h_if_cf(q, bitcast<f32>(1199570944u)));
output[o + 17u] = bitcast<u32>(h_sel_cf(q, bitcast<f32>(1199570944u)));
output[o + 18u] = bitcast<u32>(g_if_cf(q, bitcast<f32>(1199570944u)));
output[o + 19u] = bitcast<u32>(g_sel_cf(q, bitcast<f32>(1199570944u)));
output[o + 20u] = bitcast<u32>(h_if_cf(q, bitcast<f32>(1233125376u)));
output[o + 21u] = bitcast<u32>(h_sel_cf(q, bitcast<f32>(1233125376u)));
output[o + 22u] = bitcast<u32>(g_if_cf(q, bitcast<f32>(1233125376u)));
output[o + 23u] = bitcast<u32>(g_sel_cf(q, bitcast<f32>(1233125376u)));
output[o + 24u] = bitcast<u32>(h_if_cf(q, bitcast<f32>(1266679808u)));
output[o + 25u] = bitcast<u32>(h_sel_cf(q, bitcast<f32>(1266679808u)));
output[o + 26u] = bitcast<u32>(g_if_cf(q, bitcast<f32>(1266679808u)));
output[o + 27u] = bitcast<u32>(g_sel_cf(q, bitcast<f32>(1266679808u)));
output[o + 28u] = bitcast<u32>(h_if_cf(q, bitcast<f32>(1333788672u)));
output[o + 29u] = bitcast<u32>(h_sel_cf(q, bitcast<f32>(1333788672u)));
output[o + 30u] = bitcast<u32>(g_if_cf(q, bitcast<f32>(1333788672u)));
output[o + 31u] = bitcast<u32>(g_sel_cf(q, bitcast<f32>(1333788672u)));
output[o + 32u] = bitcast<u32>(h_if_cf(q, bitcast<f32>(1468006400u)));
output[o + 33u] = bitcast<u32>(h_sel_cf(q, bitcast<f32>(1468006400u)));
output[o + 34u] = bitcast<u32>(g_if_cf(q, bitcast<f32>(1468006400u)));
output[o + 35u] = bitcast<u32>(g_sel_cf(q, bitcast<f32>(1468006400u)));
output[o + 36u] = bitcast<u32>(h_if_cf(q, bitcast<f32>(1568669696u)));
output[o + 37u] = bitcast<u32>(h_sel_cf(q, bitcast<f32>(1568669696u)));
output[o + 38u] = bitcast<u32>(g_if_cf(q, bitcast<f32>(1568669696u)));
output[o + 39u] = bitcast<u32>(g_sel_cf(q, bitcast<f32>(1568669696u)));
output[o + 40u] = bitcast<u32>(h_if_cf2(q, bitcast<f32>(1149239296u)));
output[o + 41u] = bitcast<u32>(h_sel_cf2(q, bitcast<f32>(1149239296u)));
output[o + 42u] = bitcast<u32>(g_if_cf2(q, bitcast<f32>(1149239296u)));
output[o + 43u] = bitcast<u32>(g_sel_cf2(q, bitcast<f32>(1149239296u)));
output[o + 44u] = bitcast<u32>(h_if_cf2(q, bitcast<f32>(1199570944u)));
output[o + 45u] = bitcast<u32>(h_sel_cf2(q, bitcast<f32>(1199570944u)));
output[o + 46u] = bitcast<u32>(g_if_cf2(q, bitcast<f32>(1199570944u)));
output[o + 47u] = bitcast<u32>(g_sel_cf2(q, bitcast<f32>(1199570944u)));
output[o + 48u] = bitcast<u32>(h_if_cf2(q, bitcast<f32>(1233125376u)));
output[o + 49u] = bitcast<u32>(h_sel_cf2(q, bitcast<f32>(1233125376u)));
output[o + 50u] = bitcast<u32>(g_if_cf2(q, bitcast<f32>(1233125376u)));
output[o + 51u] = bitcast<u32>(g_sel_cf2(q, bitcast<f32>(1233125376u)));
output[o + 52u] = bitcast<u32>(h_if_cf2(q, bitcast<f32>(1266679808u)));
output[o + 53u] = bitcast<u32>(h_sel_cf2(q, bitcast<f32>(1266679808u)));
output[o + 54u] = bitcast<u32>(g_if_cf2(q, bitcast<f32>(1266679808u)));
output[o + 55u] = bitcast<u32>(g_sel_cf2(q, bitcast<f32>(1266679808u)));
output[o + 56u] = bitcast<u32>(h_if_cf2(q, bitcast<f32>(1333788672u)));
output[o + 57u] = bitcast<u32>(h_sel_cf2(q, bitcast<f32>(1333788672u)));
output[o + 58u] = bitcast<u32>(g_if_cf2(q, bitcast<f32>(1333788672u)));
output[o + 59u] = bitcast<u32>(g_sel_cf2(q, bitcast<f32>(1333788672u)));
output[o + 60u] = bitcast<u32>(h_if_cf2(q, bitcast<f32>(1468006400u)));
output[o + 61u] = bitcast<u32>(h_sel_cf2(q, bitcast<f32>(1468006400u)));
output[o + 62u] = bitcast<u32>(g_if_cf2(q, bitcast<f32>(1468006400u)));
output[o + 63u] = bitcast<u32>(g_sel_cf2(q, bitcast<f32>(1468006400u)));
output[o + 64u] = bitcast<u32>(h_if_cf2(q, bitcast<f32>(1568669696u)));
output[o + 65u] = bitcast<u32>(h_sel_cf2(q, bitcast<f32>(1568669696u)));
output[o + 66u] = bitcast<u32>(g_if_cf2(q, bitcast<f32>(1568669696u)));
output[o + 67u] = bitcast<u32>(g_sel_cf2(q, bitcast<f32>(1568669696u)));
output[o + 68u] = bitcast<u32>(h_if_cd(q, bitcast<f32>(1149239296u)));
output[o + 69u] = bitcast<u32>(h_sel_cd(q, bitcast<f32>(1149239296u)));
output[o + 70u] = bitcast<u32>(g_if_cd(q, bitcast<f32>(1149239296u)));
output[o + 71u] = bitcast<u32>(g_sel_cd(q, bitcast<f32>(1149239296u)));
output[o + 72u] = bitcast<u32>(h_if_cd(q, bitcast<f32>(1199570944u)));
output[o + 73u] = bitcast<u32>(h_sel_cd(q, bitcast<f32>(1199570944u)));
output[o + 74u] = bitcast<u32>(g_if_cd(q, bitcast<f32>(1199570944u)));
output[o + 75u] = bitcast<u32>(g_sel_cd(q, bitcast<f32>(1199570944u)));
output[o + 76u] = bitcast<u32>(h_if_cd(q, bitcast<f32>(1233125376u)));
output[o + 77u] = bitcast<u32>(h_sel_cd(q, bitcast<f32>(1233125376u)));
output[o + 78u] = bitcast<u32>(g_if_cd(q, bitcast<f32>(1233125376u)));
output[o + 79u] = bitcast<u32>(g_sel_cd(q, bitcast<f32>(1233125376u)));
output[o + 80u] = bitcast<u32>(h_if_cd(q, bitcast<f32>(1266679808u)));
output[o + 81u] = bitcast<u32>(h_sel_cd(q, bitcast<f32>(1266679808u)));
output[o + 82u] = bitcast<u32>(g_if_cd(q, bitcast<f32>(1266679808u)));
output[o + 83u] = bitcast<u32>(g_sel_cd(q, bitcast<f32>(1266679808u)));
output[o + 84u] = bitcast<u32>(h_if_cd(q, bitcast<f32>(1333788672u)));
output[o + 85u] = bitcast<u32>(h_sel_cd(q, bitcast<f32>(1333788672u)));
output[o + 86u] = bitcast<u32>(g_if_cd(q, bitcast<f32>(1333788672u)));
output[o + 87u] = bitcast<u32>(g_sel_cd(q, bitcast<f32>(1333788672u)));
output[o + 88u] = bitcast<u32>(h_if_cd(q, bitcast<f32>(1468006400u)));
output[o + 89u] = bitcast<u32>(h_sel_cd(q, bitcast<f32>(1468006400u)));
output[o + 90u] = bitcast<u32>(g_if_cd(q, bitcast<f32>(1468006400u)));
output[o + 91u] = bitcast<u32>(g_sel_cd(q, bitcast<f32>(1468006400u)));
output[o + 92u] = bitcast<u32>(h_if_cd(q, bitcast<f32>(1568669696u)));
output[o + 93u] = bitcast<u32>(h_sel_cd(q, bitcast<f32>(1568669696u)));
output[o + 94u] = bitcast<u32>(g_if_cd(q, bitcast<f32>(1568669696u)));
output[o + 95u] = bitcast<u32>(g_sel_cd(q, bitcast<f32>(1568669696u)));
output[o + 96u] = bitcast<u32>(h_if_cp(q, bitcast<f32>(1149239296u)));
output[o + 97u] = bitcast<u32>(h_sel_cp(q, bitcast<f32>(1149239296u)));
output[o + 98u] = bitcast<u32>(g_if_cp(q, bitcast<f32>(1149239296u)));
output[o + 99u] = bitcast<u32>(g_sel_cp(q, bitcast<f32>(1149239296u)));
output[o + 100u] = bitcast<u32>(h_if_cp(q, bitcast<f32>(1199570944u)));
output[o + 101u] = bitcast<u32>(h_sel_cp(q, bitcast<f32>(1199570944u)));
output[o + 102u] = bitcast<u32>(g_if_cp(q, bitcast<f32>(1199570944u)));
output[o + 103u] = bitcast<u32>(g_sel_cp(q, bitcast<f32>(1199570944u)));
output[o + 104u] = bitcast<u32>(h_if_cp(q, bitcast<f32>(1233125376u)));
output[o + 105u] = bitcast<u32>(h_sel_cp(q, bitcast<f32>(1233125376u)));
output[o + 106u] = bitcast<u32>(g_if_cp(q, bitcast<f32>(1233125376u)));
output[o + 107u] = bitcast<u32>(g_sel_cp(q, bitcast<f32>(1233125376u)));
output[o + 108u] = bitcast<u32>(h_if_cp(q, bitcast<f32>(1266679808u)));
output[o + 109u] = bitcast<u32>(h_sel_cp(q, bitcast<f32>(1266679808u)));
output[o + 110u] = bitcast<u32>(g_if_cp(q, bitcast<f32>(1266679808u)));
output[o + 111u] = bitcast<u32>(g_sel_cp(q, bitcast<f32>(1266679808u)));
output[o + 112u] = bitcast<u32>(h_if_cp(q, bitcast<f32>(1333788672u)));
output[o + 113u] = bitcast<u32>(h_sel_cp(q, bitcast<f32>(1333788672u)));
output[o + 114u] = bitcast<u32>(g_if_cp(q, bitcast<f32>(1333788672u)));
output[o + 115u] = bitcast<u32>(g_sel_cp(q, bitcast<f32>(1333788672u)));
output[o + 116u] = bitcast<u32>(h_if_cp(q, bitcast<f32>(1468006400u)));
output[o + 117u] = bitcast<u32>(h_sel_cp(q, bitcast<f32>(1468006400u)));
output[o + 118u] = bitcast<u32>(g_if_cp(q, bitcast<f32>(1468006400u)));
output[o + 119u] = bitcast<u32>(g_sel_cp(q, bitcast<f32>(1468006400u)));
output[o + 120u] = bitcast<u32>(h_if_cp(q, bitcast<f32>(1568669696u)));
output[o + 121u] = bitcast<u32>(h_sel_cp(q, bitcast<f32>(1568669696u)));
output[o + 122u] = bitcast<u32>(g_if_cp(q, bitcast<f32>(1568669696u)));
output[o + 123u] = bitcast<u32>(g_sel_cp(q, bitcast<f32>(1568669696u)));
output[o + 124u] = bitcast<u32>(q * 2.0);
output[o + 125u] = bitcast<u32>(q * 0.5);
}
