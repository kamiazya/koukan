// Decides edges by the wetness of the paper: the edge of a wash of thinned paint (watercolour, ink, tint) depends on
// how wet the paper was when it was laid. A painter passes only the shares and widths `CvWetHand`; this layer decides
// the state of the edge at each place, `CvWetEdge`.
//
// The states of an edge:
// - Dry paper (wet-on-dry): a sharp edge of 1 to 3 px. Water dries first at the edge and flows there from the inside,
//   carrying pigment, so a dark line remains inside the edge (edge darkening, Curtis et al. 1997,
//   "Computer-Generated Watercolor")
// - Damp paper (satin, damp): a narrow bleed of 3 to 9 px with a thin dark shadow (six stages of wetness,
//   handprint.com on wet-in-wet)
// - Wet paper (glistening, soaked): the paint spreads into its neighbour and the edge disappears. Not a wide blur:
//   the difference between light and dark itself is gone (a lost edge)
//
// Here sharp edges and narrow bleeds alternate along one border over the length `run`, and no edge becomes a wide
// blur.

import package::color::value_noise;

// The shares and the widths of the edges by wetness, from the painter (lengths in px of a picture 1200 px high)
public struct CvWetHand {
    // The length over which the wetness alternates along one border
    run: f32,
    // The shares of dry and of damp edges (together at most 1; the rest are wet edges, which disappear)
    dry: f32,
    damp: f32,
    // Half the width of an edge: dry, damp
    hard_w: f32,
    damp_w: f32,
    // The length over which a plane fades into its neighbour at a wet edge
    lose: f32,
    // The thin dark shadow of a damp edge (relative to 1, the gathered pigment of a dry edge)
    shadow: f32,
    // The share by which an edge follows the wide wetness of the wash (the pools of the caller; 0 uses only the
    // wetness of each stretch)
    follow: f32,
};

// The state of the edge at a place
public struct CvWetEdge {
    // The weights of dry, damp and wet (they add up to 1)
    hard: f32,
    damp: f32,
    lost: f32,
    // Half the width of the edge (px, before the scale factor)
    width: f32,
    // The pigment gathered inside the edge (0 to 1)
    rim: f32,
};

// Makes noise, which gathers in the middle, nearly uniform over 0 to 1, so that it can be divided by shares
fn cv_wet_even(n: f32) -> f32 {
    return smoothstep(0.14, 0.86, n);
}

// The state of the edge of the wash [seed] at the pixel [p] (px, with the factor [scale] to a picture 1200 px high).
// [wide] is the wide wetness of the wash of the caller (0 to 1, more water when larger; 0.5 without one), [firm] the
// share of dry edges that the caller keeps (0 to 1, small away from the focus and in fog; what is taken away becomes
// damp edges)
public fn cv_wet_edge(p: vec2<f32>, seed: f32, scale: f32, wide: f32, firm: f32, hand: CvWetHand) -> CvWetEdge {
    let q = p / (hand.run * scale);
    // (Two scales: stretches of equal length look like a dotted line)
    let local = cv_wet_even(0.65 * value_noise(q + seed * 2.3 + 411.0) + 0.35 * value_noise(q * 2.7 + seed * 3.1 + 433.0));
    let f = mix(local, wide, hand.follow);
    let edge = 0.04;
    let dry = (1.0 - smoothstep(hand.dry - edge, hand.dry + edge, f)) * firm;
    let lost = smoothstep(hand.dry + hand.damp - edge, hand.dry + hand.damp + edge, f);
    let damp = 1.0 - dry - lost;
    return CvWetEdge(dry, damp, lost, dry * hand.hard_w + (damp + lost) * hand.damp_w, dry + hand.shadow * damp);
}

// The cover of a plane (0 to 1), from the distance [d] to its edge (px, positive inside) and the state of the edge.
// Dry and damp edges change over their width; at a wet edge the plane fades into its neighbour over the length `lose`
// (the plane itself is thin beside the edge, which is not a widely blurred edge)
public fn cv_wet_cover(d: f32, scale: f32, e: CvWetEdge, hand: CvWetHand) -> f32 {
    let cover = smoothstep(-1.0, 1.0, d / (e.width * scale));
    return cover * mix(1.0, smoothstep(0.0, hand.lose * scale, d), e.lost);
}

// Finishes the border of two planes at which a wash stops (a ridge or a shore, such as sky against land) by the
// wetness of the edge: on dry stretches the brush runs dry
// and the colour beyond remains on the heights of the paper, on damp ones it bleeds in narrowly, and on wet ones the
// planes melt together and the border disappears (a lost edge)
public struct CvBorderHand {
    // How far to look for a border (px). A wet stretch spreads to the other side by 0.35 of this length
    reach: f32,
    // The width of the broken paint on dry stretches, and of the bleed on damp ones (px)
    dry_w: f32,
    damp_w: f32,
    // How strongly the colour is drawn to the colour beyond
    strength: f32,
    // How broken the paint is on dry stretches (0 is not broken, for painters on wet paper)
    broken: f32,
    // How far this side is drawn to the colour beyond too on wet stretches, so that the border itself disappears (0
    // to 1; this side melts over 0.6 of reach)
    merge: f32,
    // The share by which the difference in lightness chooses the wetness (0 to 1): a border of similar lightness
    // melts, one of great difference stays sharp (lost and found edges)
    by_contrast: f32,
};

// Chooses the state [e] of an edge again by the difference in lightness [gap] of its two sides (0 to 1): a border
// with a small difference is wet and melts, one with a large difference is dry and sharp
public fn cv_wet_by_contrast(e: CvWetEdge, gap: f32, amount: f32) -> CvWetEdge {
    let near = (1.0 - smoothstep(0.04, 0.16, gap)) * amount;
    let far = smoothstep(0.2, 0.4, gap) * amount;
    let lost = mix(e.lost, 1.0, near) * (1.0 - far);
    let hard = mix(e.hard, 1.0 - lost, far) * (1.0 - near);
    let damp = max(1.0 - lost - hard, 0.0);
    return CvWetEdge(hard, damp, lost, e.width, e.rim);
}

// Finishes a border: the colour here [c], the colour beyond [other], the distance to the border [d] (px, with the
// scale factor). [upper] is the side into which a bleed and a melt spread (the sky; broken paint on the land side),
// [tooth] the height of the paper (0 to 1). The difference in lightness is that of the two sides (to the power 1/2.2,
// near sRGB)
public fn cv_border(c: vec3<f32>, other: vec3<f32>, upper: bool, d: f32, e0: CvWetEdge, tooth: f32, p: vec2<f32>, scale: f32,
    hand: CvBorderHand) -> vec3<f32> {
    let w = vec3(0.2126, 0.7152, 0.0722);
    let e = cv_wet_by_contrast(e0, abs(pow(dot(c, w), 0.4545) - pow(dot(other, w), 0.4545)), hand.by_contrast);
    if upper {
        let bleed = e.damp * (1.0 - smoothstep(0.0, hand.damp_w * scale, d)) * (0.5 + 0.5 * value_noise(p / (5.0 * scale) + 251.0));
        let spread = e.lost * exp(-d / (0.35 * hand.reach * scale));
        return mix(c, other, hand.strength * max(bleed, spread));
    }
    // (Broken paint only in pieces of about 25 px of the dry stretches: everywhere, it looked like a thin bright
    // dotted outline along the border)
    let gap = e.hard * smoothstep(0.62, 0.72, value_noise(p / (25.0 * scale) + 263.0)) * smoothstep(0.5, 0.65, tooth)
        * (1.0 - smoothstep(0.0, hand.dry_w * scale, d));
    let fade = e.lost * exp(-d / (0.6 * hand.reach * scale));
    return mix(c, other, max(hand.broken * gap, hand.merge * hand.strength * fade));
}
