import package::pigment_mix::{Pigment};

// The table of the pigments of painting (generated from approximate reflectance spectra and hiding powers, which
// follow descriptions in the literature and are not measurements). The bands are r, g and b of linear sRGB; k is
// absorption, s scattering (per layer of thickness 1), and grain how easily the grains settle in watercolour.
// pigment.wgsl uses it.
// Prussian blue (bero-ai): a weak peak of reflectance near 460 nm, absorbs the rest (hiding 0.1, grain 0.0)
public const PG_BERO = Pigment(vec3(19.99888, 7.66082, 1.47280), vec3(0.8000, 0.8000, 0.8000), 0.00);
// Indigo (ai): absorption peaks at 660 nm, reflects from 700 nm, and a little blue-violet. The indigo of British
// watercolour is the same dye (hiding 0.05, grain 0.0)
public const PG_AI = Pigment(vec3(5.48887, 4.86540, 1.27485), vec3(0.4000, 0.4000, 0.4000), 0.00);
// Orpiment (sekio): a yellow that rises at 500 nm (hiding 0.5, grain 0.0)
public const PG_SEKIO = Pigment(vec3(0.05051, 0.27366, 28.57804), vec3(4.0000, 4.0000, 4.0000), 0.00);
// Bengara: a red iron oxide that rises at 585 nm (the light red of British watercolour is the same oxide) (hiding
// 0.8, grain 0.4)
public const PG_BENGARA = Pigment(vec3(1.76913, 34.95948, 69.40402), vec3(6.4000, 6.4000, 6.4000), 0.40);
// Beni: carthamin of safflower, absorption peaks at 525 nm (pink to crimson) (hiding 0.03, grain 0.0)
public const PG_BENI = Pigment(vec3(0.00849, 0.39957, 0.03588), vec3(0.2400, 0.2400, 0.2400), 0.00);
// Sumi: low and flat at every wavelength (hiding 0.3, grain 0.0)
public const PG_SUMI = Pigment(vec3(24.32688, 24.31394, 24.32328), vec3(2.4000, 2.4000, 2.4000), 0.00);
// Washi: a yellowish white (absorbs a little blue), the ground of a print (hiding 1.0, grain 0.0)
public const PG_WASHI = Pigment(vec3(0.08686, 0.10665, 0.43979), vec3(8.0000, 8.0000, 8.0000), 0.00);
// Lead white: slightly warm (absorbs some blue), opaque (hiding 1.0, grain 0.0)
public const PG_LEAD_WHITE = Pigment(vec3(0.04561, 0.04402, 0.11162), vec3(8.0000, 8.0000, 8.0000), 0.00);
// Zinc white: without a tint, hides less than lead white (hiding 0.6, grain 0.0)
public const PG_ZINC_WHITE = Pigment(vec3(0.03936, 0.03918, 0.03928), vec3(4.8000, 4.8000, 4.8000), 0.00);
// Cadmium yellow: rises sharply at 510 nm (hiding 0.85, grain 0.0)
public const PG_CADMIUM_YELLOW = Pigment(vec3(0.00068, 0.21745, 236.49300), vec3(6.8000, 6.8000, 6.8000), 0.00);
// Chrome yellow: the warm yellow of lead chromate, rises at 520 nm (hiding 0.9, grain 0.0)
public const PG_CHROME_YELLOW = Pigment(vec3(0.00072, 0.86063, 196.06949), vec3(7.2000, 7.2000, 7.2000), 0.00);
// Cadmium orange: an orange that rises at 565 nm (hiding 0.85, grain 0.0)
public const PG_CADMIUM_ORANGE = Pigment(vec3(0.00068, 12.64030, 202.90697), vec3(6.8000, 6.8000, 6.8000), 0.00);
// Yellow ochre: a yellow iron oxide, rises gently (hiding 0.7, grain 0.4)
public const PG_YELLOW_OCHRE = Pigment(vec3(0.74067, 4.48127, 43.13406), vec3(5.6000, 5.6000, 5.6000), 0.40);
// Burnt sienna: a red-brown of burnt earth, transparent (a common paint of British watercolour painters in the early
// 19th century) (hiding 0.5, grain 0.5)
public const PG_BURNT_SIENNA = Pigment(vec3(1.68345, 13.50029, 42.92944), vec3(4.0000, 4.0000, 4.0000), 0.50);
// Gamboge: a transparent yellow resin (the yellow of British watercolour of the same time) (hiding 0.05, grain 0.0)
public const PG_GAMBOGE = Pigment(vec3(0.00036, 0.02933, 5.99078), vec3(0.4000, 0.4000, 0.4000), 0.00);
// Sepia: the dark brown of cuttlefish ink (the darks of British watercolour of the same time) (hiding 0.3, grain 0.2)
public const PG_SEPIA = Pigment(vec3(7.27234, 13.56895, 21.09102), vec3(2.4000, 2.4000, 2.4000), 0.20);
// Vermilion: the red of mercury sulfide, rises sharply at 595 nm (hiding 0.9, grain 0.0)
public const PG_VERMILION = Pigment(vec3(0.39080, 80.95908, 101.09951), vec3(7.2000, 7.2000, 7.2000), 0.00);
// Madder lake (deep madder): a lake of alizarin, a transparent red-violet that absorbs 500 to 570 nm (hiding 0.04,
// grain 0.0)
public const PG_MADDER = Pigment(vec3(0.20502, 3.07128, 1.91298), vec3(0.3200, 0.3200, 0.3200), 0.00);
// Cobalt blue: reflects near 460 nm, and weakly red from 660 nm (hiding 0.4, grain 0.6)
public const PG_COBALT_BLUE = Pigment(vec3(80.08922, 18.63380, 1.14649), vec3(3.2000, 3.2000, 3.2000), 0.60);
// Cerulean blue: a greenish sky blue, opaque (hiding 0.6, grain 0.7)
public const PG_CERULEAN = Pigment(vec3(264.03917, 6.50414, 2.77185), vec3(4.8000, 4.8000, 4.8000), 0.70);
// Ultramarine: reflects near 450 nm, and red from 680 nm (violet tinge), transparent (hiding 0.15, grain 0.9)
public const PG_ULTRAMARINE = Pigment(vec3(11.21078, 16.13277, 0.52264), vec3(1.2000, 1.2000, 1.2000), 0.90);
// Viridian: a transparent blue-green (vert émeraude) (hiding 0.1, grain 0.3)
public const PG_VIRIDIAN = Pigment(vec3(34.70156, 1.42747, 3.04518), vec3(0.8000, 0.8000, 0.8000), 0.30);
// Emerald green: a bright copper green (hiding 0.5, grain 0.0)
public const PG_EMERALD_GREEN = Pigment(vec3(199.07939, 0.84379, 10.80824), vec3(4.0000, 4.0000, 4.0000), 0.00);
// Cobalt violet: a pale violet that absorbs 540 nm (hiding 0.4, grain 0.0)
public const PG_COBALT_VIOLET = Pigment(vec3(2.49745, 16.68354, 3.45318), vec3(3.2000, 3.2000, 3.2000), 0.00);
