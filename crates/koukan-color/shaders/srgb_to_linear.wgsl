fn srgb_to_linear(v: vec3<f32>) -> vec3<f32> {
    let curve = pow((max(v, vec3(0.04045)) + 0.055) / 1.055, vec3(2.4));
    return select(curve, v / 12.92, v <= vec3(0.04045));
}
