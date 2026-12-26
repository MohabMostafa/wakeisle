//! The lands of Block World. The flight passes through one after the other, and each of them has its
//! own weather, light, people and animals.

use super::globe::V;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Land {
    /// A sunny day over green hills.
    Meadow,
    /// Woods and ponds in the rain.
    Rain,
    /// Sand and cactuses at sunset.
    Desert,
    /// Blossom under the moon.
    Night,
    /// Mountains and pines while it snows.
    Snow,
    /// Red woods in the mist of an autumn morning.
    Autumn,
}

/// The order they come in, and how many blocks each of them is long. The sunny one is the shortest.
pub const LANDS: [(Land, f32); 6] = [(Land::Meadow, 190.0), (Land::Rain, 230.0), (Land::Desert, 210.0), (Land::Night, 230.0), (Land::Snow, 230.0), (Land::Autumn, 220.0)];
pub fn round() -> f32 {
    LANDS.iter().map(|l| l.1).sum()
}

/// Where something is along the way: which land, how far into it from 0 to 1, and the same for the
/// land next to it with how much that one counts, up to a half right at the border.
pub fn border(s: f32, wide: f32) -> (usize, f32, usize, f32, f32) {
    let mut s = s.rem_euclid(round());
    let mut i = 0;
    while i + 1 < LANDS.len() && s >= LANDS[i].1 {
        s -= LANDS[i].1;
        i += 1;
    }
    let (n, long) = (LANDS.len(), LANDS[i].1);
    if s < wide {
        let j = (i + n - 1) % n;
        (i, s / long, j, 1.0 + s / LANDS[j].1, 0.5 - 0.5 * s / wide)
    } else if long - s < wide {
        let j = (i + 1) % n;
        (i, s / long, j, (s - long) / LANDS[j].1, 0.5 - 0.5 * (long - s) / wide)
    } else {
        (i, s / long, i, s / long, 0.0)
    }
}

fn rgb(v: u32) -> V {
    [16, 8, 0].map(|s| (v >> s & 255) as f32 / 255.0)
}

/// Light and weather. All of it can be mixed, so that one land passes into the next.
#[derive(Clone, Copy)]
pub struct Air {
    /// The sky above, at the horizon, and near the sun.
    pub high: V,
    pub low: V,
    pub glow: V,
    /// Light straight from the sun or the moon, and light from everywhere.
    pub sun: V,
    pub shade: V,
    pub cloud: V,
    /// How rare clouds are, and how dense.
    pub cover: f32,
    pub thick: f32,
    pub stars: f32,
    /// 1 is a sun, -1 a moon, and 0 neither.
    pub disc: f32,
    /// How high it stands, and which way, seen from the middle of the view.
    pub tall: f32,
    pub aside: f32,
    /// How much torches add.
    pub torch: f32,
    /// Where the haze begins, as a share of how far one can see.
    pub haze: f32,
    pub rain: f32,
    pub snow: f32,
    pub leaf: f32,
}

impl Air {
    /// What the weather is like somewhere along the way.
    pub fn at(s: f32) -> Air {
        let (i, p, j, q, k) = border(s, 30.0);
        let of = |i: usize, p: f32| {
            let a = LANDS[i].0.air();
            Air { aside: a.aside + (p - 0.5) * 1.9, ..a }
        };
        of(i, p).mix(&of(j, q), k)
    }

    fn mix(&self, o: &Air, t: f32) -> Air {
        let f = |a: f32, b: f32| a + (b - a) * t;
        let v = |a: V, b: V| std::array::from_fn(|i| f(a[i], b[i]));
        Air {
            high: v(self.high, o.high),
            low: v(self.low, o.low),
            glow: v(self.glow, o.glow),
            sun: v(self.sun, o.sun),
            shade: v(self.shade, o.shade),
            cloud: v(self.cloud, o.cloud),
            cover: f(self.cover, o.cover),
            thick: f(self.thick, o.thick),
            stars: f(self.stars, o.stars),
            disc: f(self.disc, o.disc),
            tall: f(self.tall, o.tall),
            aside: f(self.aside, o.aside),
            torch: f(self.torch, o.torch),
            haze: f(self.haze, o.haze),
            rain: f(self.rain, o.rain),
            snow: f(self.snow, o.snow),
            leaf: f(self.leaf, o.leaf),
        }
    }
}

impl Land {
    fn air(self) -> Air {
        let night = Air {
            high: rgb(0x060a1a),
            low: rgb(0x1a2a4c),
            glow: rgb(0x4a2a3c),
            sun: [0.11, 0.13, 0.20],
            shade: [0.22, 0.27, 0.40],
            cloud: rgb(0x323e54),
            cover: 0.60,
            thick: 0.55,
            stars: 1.0,
            disc: -1.0,
            tall: 0.27,
            aside: 0.0,
            torch: 1.0,
            haze: 0.48,
            rain: 0.0,
            snow: 0.0,
            leaf: 0.0,
        };
        match self {
            Land::Night => night,
            // The sky is a deep blue, as a pale one would be too much light for a screen at rest.
            Land::Meadow => Air {
                high: rgb(0x0f3c8a),
                low: rgb(0x2e6a8b),
                glow: rgb(0x3c728b),
                sun: [0.90, 0.81, 0.60],
                shade: [0.24, 0.30, 0.40],
                cloud: rgb(0xa4b2c0),
                cover: 0.68,
                thick: 0.9,
                stars: 0.0,
                disc: 1.0,
                tall: 0.62,
                // It stands behind the viewer, and lights everything from the front.
                aside: 2.4,
                torch: 0.30,
                haze: 0.52,
                ..night
            },
            Land::Rain => Air {
                high: rgb(0x0f161d),
                low: rgb(0x26343c),
                glow: rgb(0x26343c),
                sun: [0.0; 3],
                shade: [0.31, 0.38, 0.42],
                cloud: rgb(0x182128),
                cover: 0.44,
                thick: 0.8,
                stars: 0.0,
                disc: 0.0,
                tall: 0.5,
                haze: 0.24,
                rain: 1.0,
                ..night
            },
            Land::Desert => Air {
                high: rgb(0x1e2050),
                low: rgb(0x5c342e),
                glow: rgb(0x8a4820),
                sun: [0.76, 0.40, 0.17],
                shade: [0.22, 0.20, 0.31],
                cloud: rgb(0x6c3a44),
                cover: 0.64,
                thick: 0.7,
                stars: 0.15,
                disc: 1.0,
                tall: 0.17,
                torch: 0.8,
                haze: 0.46,
                ..night
            },
            Land::Snow => Air {
                high: rgb(0x141d2a),
                low: rgb(0x38485c),
                glow: rgb(0x38485c),
                sun: [0.0; 3],
                shade: [0.28, 0.33, 0.43],
                cloud: rgb(0x28343f),
                cover: 0.50,
                thick: 0.7,
                stars: 0.0,
                disc: 0.0,
                tall: 0.4,
                haze: 0.26,
                snow: 1.0,
                ..night
            },
            Land::Autumn => Air {
                high: rgb(0x262a40),
                low: rgb(0x5c5660),
                glow: rgb(0x80685c),
                sun: [0.56, 0.40, 0.24],
                shade: [0.26, 0.26, 0.31],
                cloud: rgb(0x4c464c),
                thick: 0.5,
                stars: 0.0,
                disc: 0.35,
                tall: 0.42,
                aside: 2.4,
                torch: 0.8,
                haze: 0.24,
                leaf: 1.0,
                ..night
            },
        }
    }

    /// How much higher the ground lies, how hilly it is, and how many mountains there are.
    pub fn shape(self) -> V {
        match self {
            Land::Meadow => [5.0, 0.75, 0.4],
            Land::Rain => [0.5, 0.6, 0.2],
            Land::Desert => [7.0, 0.5, 0.0],
            Land::Night => [3.0, 1.0, 1.0],
            Land::Snow => [5.0, 1.0, 1.5],
            Land::Autumn => [4.0, 0.9, 0.5],
        }
    }
}

/// A box that is part of a person or an animal: middle, half size, colour, and what is drawn on its
/// front: 1 a face, 2 a snout. 3 is a lantern, which shines by itself.
#[derive(Clone, Copy)]
pub struct Part {
    pub mid: V,
    pub half: V,
    pub color: u32,
    pub face: u8,
}
fn part(mid: V, half: V, color: u32) -> Part {
    Part { mid, half, color, face: 0 }
}

/// Someone who lives there, dressed for the weather. Also gives how far they reach.
pub fn person(land: Land, q: u32, step: f32) -> (Vec<Part>, f32) {
    let pick = |list: &[u32], n: u32| list[(q >> n) as usize % list.len()];
    let skin = pick(&[0xe8b890, 0xb87c50, 0x805030], 7);
    let (coat, legs) = match land {
        Land::Meadow => (pick(&[0x3f7ac0, 0xb84a3a, 0x4f9a50, 0xc89a3a, 0xd8d0c0], 3), 0x3a4060),
        Land::Rain => (pick(&[0xd8b030, 0xc87a28, 0x3a8a7a, 0x3a6aa0], 3), 0x2a3038),
        Land::Desert => (pick(&[0xe0d4b8, 0xc8a878, 0xb86a4a, 0x5a8a90], 3), 0x8a7050),
        Land::Night => (pick(&[0x3f5ac0, 0x8a5ab0, 0x3a9a9a, 0xb84a6a], 3), 0x343a58),
        Land::Snow => (pick(&[0x7a5638, 0x4a6a8a, 0x8a3a3a, 0x5a5a62], 3), 0x3a3430),
        Land::Autumn => (pick(&[0x8a4a2a, 0x6a6a34, 0x9a7a3a, 0x5a4660], 3), 0x4a3a30),
    };
    // Those who live where it snows wear thick coats.
    let fat = if land == Land::Snow { 0.05 } else { 0.0 };
    let mut o = vec![
        part([0.0, 0.98, 0.0], [0.25 + fat, 0.32, 0.14 + fat], coat),
        part([-0.33 - fat, 1.0, -step], [0.08 + fat * 0.5, 0.3, 0.1 + fat * 0.5], coat),
        part([0.33 + fat, 1.0, step], [0.08 + fat * 0.5, 0.3, 0.1 + fat * 0.5], coat),
        Part { face: 1, ..part([0.0, 1.54, 0.0], [0.24, 0.24, 0.24], skin) },
    ];
    if land == Land::Desert && q.is_multiple_of(3) {
        // A long light coat against the sun.
        o.push(part([0.0, 0.40, step * 0.3], [0.27, 0.36, 0.17], coat));
    } else {
        o.push(part([-0.12, 0.33, step], [0.11 + fat * 0.4, 0.33, 0.12], legs));
        o.push(part([0.12, 0.33, -step], [0.11 + fat * 0.4, 0.33, 0.12], legs));
    }
    let mut reach = 1.35;
    match land {
        // Straw hats with a wide brim.
        Land::Meadow | Land::Desert => {
            let straw = pick(&[0xd8c070, 0xc8a858, 0xe0d098], 10);
            o.push(part([0.0, 1.80, 0.0], [0.42, 0.03, 0.42], straw));
            o.push(part([0.0, 1.90, 0.0], [0.22, 0.09, 0.22], straw));
        }
        // Hoods, and an umbrella for every other one.
        Land::Rain => {
            o.push(part([0.0, 1.60, -0.05], [0.27, 0.25, 0.24], coat));
            if q >> 12 & 1 == 0 {
                let tone = pick(&[0xc03a3a, 0x3a70c0, 0xd8a030, 0x4a9a5a, 0xa04a9a], 13);
                o.push(part([0.33, 1.75, 0.18], [0.025, 0.55, 0.025], 0x3a3a40));
                o.push(part([0.2, 2.30, 0.1], [0.68, 0.05, 0.68], tone));
                o.push(part([0.2, 2.40, 0.1], [0.42, 0.05, 0.42], tone));
                reach = 1.75;
            }
        }
        // A lantern in the hand.
        Land::Night => {
            o.push(part([0.0, 1.80, -0.01], [0.27, 0.06, 0.27], pick(&[0x6a4424, 0x2a2430, 0x8a3a4a], 10)));
            if q >> 12 & 1 == 0 {
                o.push(Part { face: 3, ..part([0.40, 0.56, step + 0.12], [0.10, 0.13, 0.10], 0xffd070) });
            }
        }
        // Fur hats and scarves.
        Land::Snow => {
            o.push(part([0.0, 1.82, -0.01], [0.29, 0.13, 0.29], pick(&[0x4a3626, 0xd8d0c4, 0x2e2a2a], 10)));
            o.push(part([0.0, 1.33, 0.02], [0.27, 0.07, 0.20], pick(&[0xc83a3a, 0x3a8a5a, 0xd8a83a], 13)));
        }
        Land::Autumn => {
            o.push(part([0.0, 1.81, 0.02], [0.27, 0.07, 0.29], pick(&[0x5a4030, 0x3a4438, 0x7a3a2a], 10)));
            o.push(part([0.0, 1.33, 0.02], [0.25, 0.06, 0.18], pick(&[0xc8742a, 0x8a2f2a, 0x4a6a5a], 13)));
            // Some carry a pumpkin home.
            if q >> 12 & 3 == 0 {
                o.push(part([0.0, 0.98, 0.36], [0.19, 0.16, 0.19], 0xd87a24));
            }
        }
    }
    (o, reach)
}

/// An animal on four legs: coat, colour of the head and legs, half its body, how long its legs are,
/// and where its head is: how much higher and further than the body, and how large.
fn four(coat: u32, skin: u32, b: V, leg: f32, (up, on, head): (f32, f32, f32), step: f32) -> Vec<Part> {
    let y = leg + b[1];
    let mut o = vec![part([0.0, y, 0.0], b, coat), Part { face: 2, ..part([0.0, y + up, b[2] + on], [head; 3], skin) }];
    let (x, z, thin) = (b[0] * 0.62, b[2] * 0.7, (b[0] * 0.3).max(0.04));
    let step = step * (leg * 1.8).min(1.0);
    for (x, z, s) in [(-x, z, 1.0), (x, z, -1.0), (-x, -z, -1.0), (x, -z, 1.0)] {
        o.push(part([x, leg / 2.0, z + step * s], [thin, leg / 2.0, thin], skin));
    }
    o
}

/// One of the animals that live there.
pub fn beast(land: Land, q: u32, step: f32) -> (Vec<Part>, f32) {
    let ears = |o: &mut Vec<Part>, (x, y, z): (f32, f32, f32), half: V, color: u32| {
        o.push(part([-x, y, z], half, color));
        o.push(part([x, y, z], half, color));
    };
    let kind = (q >> 3) % 4;
    let mut reach = 1.3;
    let o = match (land, kind) {
        // Sheep, cows, pigs and hens.
        (Land::Meadow, 0) => four(0xe8e4dc, 0xd8b8a0, [0.32, 0.3, 0.52], 0.5, (0.25, 0.14, 0.2), step),
        (Land::Meadow, 1) => {
            let mut o = four(0x5a3c28, 0x6a4a34, [0.38, 0.36, 0.62], 0.56, (0.28, 0.16, 0.23), step);
            o.push(part([0.1, 0.98, -0.1], [0.30, 0.31, 0.25], 0xe0d8cc));
            o
        }
        (Land::Meadow, 2) => four(0xe8a0a0, 0xe89a9a, [0.27, 0.25, 0.42], 0.34, (0.08, 0.12, 0.2), step),
        (Land::Meadow, _) => {
            let mut o = four(0xf4f0e8, 0xe8c050, [0.15, 0.16, 0.2], 0.2, (0.24, 0.02, 0.1), step);
            o.push(part([0.0, 0.74, 0.22], [0.03, 0.05, 0.07], 0xd03a30));
            o
        }
        // Frogs, tortoises, boars and herons.
        (Land::Rain, 0) => {
            let mut o = four(0x5aa03a, 0x6ab448, [0.18, 0.12, 0.2], 0.08, (0.08, 0.05, 0.13), step);
            ears(&mut o, (0.09, 0.44, 0.28), [0.045, 0.045, 0.045], 0xe8d850);
            o
        }
        (Land::Rain, 1) => {
            let mut o = four(0x4a5a2c, 0x8a9a5a, [0.34, 0.14, 0.42], 0.14, (0.0, 0.16, 0.11), step);
            o.push(part([0.0, 0.48, 0.0], [0.24, 0.08, 0.30], 0x5e7038));
            o
        }
        (Land::Rain, 2) => {
            let mut o = four(0x4a3830, 0x584238, [0.26, 0.28, 0.48], 0.32, (0.0, 0.14, 0.2), step);
            ears(&mut o, (0.14, 0.50, 0.80), [0.03, 0.08, 0.04], 0xe8e0d0);
            o
        }
        (Land::Rain, _) => {
            let mut o = vec![part([0.0, 0.92, 0.0], [0.14, 0.15, 0.28], 0x8a9cac), part([0.0, 1.24, 0.24], [0.05, 0.28, 0.05], 0xb4c0ca)];
            o.push(part([0.0, 1.54, 0.30], [0.08, 0.07, 0.11], 0xd4dce2));
            o.push(part([0.0, 1.53, 0.52], [0.025, 0.025, 0.15], 0xe0a030));
            ears(&mut o, (0.07, 0.39, 0.0), [0.025, 0.39, 0.025], 0xc08a40);
            o
        }
        // Camels, small foxes with large ears, and lizards.
        (Land::Desert, 0 | 1) => {
            let mut o = four(0xc09058, 0xb4844e, [0.32, 0.32, 0.62], 0.85, (0.72, 0.42, 0.17), step);
            o.push(part([0.0, 1.58, -0.05], [0.18, 0.16, 0.22], 0xa87a44));
            o.push(part([0.0, 1.48, 0.80], [0.10, 0.42, 0.12], 0xc09058));
            if kind == 0 {
                o.push(part([0.0, 1.30, -0.05], [0.34, 0.20, 0.34], 0xa83a34));
            }
            reach = 1.7;
            o
        }
        (Land::Desert, 2) => {
            let mut o = four(0xe0bc84, 0xecd0a0, [0.12, 0.12, 0.24], 0.2, (0.16, 0.05, 0.11), step);
            ears(&mut o, (0.09, 0.66, 0.29), [0.045, 0.12, 0.02], 0xe0bc84);
            o.push(part([0.0, 0.34, -0.38], [0.06, 0.06, 0.16], 0xc89a60));
            o
        }
        (Land::Desert, _) => {
            let mut o = four(0x9a8a3c, 0xb0a04c, [0.12, 0.07, 0.32], 0.09, (0.03, 0.08, 0.09), step);
            o.push(part([0.0, 0.14, -0.52], [0.05, 0.05, 0.24], 0x8a7a34));
            o
        }
        // Rabbits, deer, cats and hedgehogs.
        (Land::Night, 0) => {
            let mut o = four(0xc8b8a8, 0xd8ccc0, [0.13, 0.13, 0.19], 0.12, (0.14, 0.04, 0.11), step);
            ears(&mut o, (0.05, 0.66, 0.2), [0.03, 0.15, 0.025], 0xe0b8b0);
            o.push(part([0.0, 0.28, -0.22], [0.05, 0.05, 0.05], 0xf4f0ec));
            o
        }
        (Land::Night, 1) => deer(0xa87c50, 0x9a7048, false, step),
        (Land::Night, 2) => {
            let mut o = four(0x3a3640, 0x4a4650, [0.11, 0.12, 0.26], 0.2, (0.16, 0.04, 0.12), step);
            ears(&mut o, (0.08, 0.64, 0.28), [0.03, 0.05, 0.02], 0x3a3640);
            o.push(part([0.0, 0.56, -0.28], [0.03, 0.18, 0.03], 0x3a3640));
            o
        }
        // Polar bears, penguins, reindeer and white foxes.
        (Land::Snow, 0) => {
            let mut o = four(0xe8e6de, 0xf0eee8, [0.46, 0.42, 0.78], 0.44, (0.10, 0.18, 0.25), step);
            ears(&mut o, (0.17, 1.24, 0.95), [0.06, 0.06, 0.03], 0xd8d4c8);
            reach = 1.6;
            o
        }
        (Land::Snow, 1) => {
            let mut o = vec![part([0.0, 0.44, 0.0], [0.19, 0.32, 0.15], 0x23262e), part([0.0, 0.42, 0.10], [0.13, 0.27, 0.07], 0xf0f0ec)];
            o.push(part([0.0, 0.90, 0.02], [0.14, 0.14, 0.14], 0x23262e));
            o.push(part([0.0, 0.87, 0.20], [0.05, 0.03, 0.08], 0xf0a030));
            ears(&mut o, (0.23, 0.48, 0.0), [0.035, 0.24, 0.10], 0x2c303a);
            o.push(part([-0.09, 0.06, 0.05 + step * 0.4], [0.07, 0.06, 0.11], 0xf0a030));
            o.push(part([0.09, 0.06, 0.05 - step * 0.4], [0.07, 0.06, 0.11], 0xf0a030));
            o
        }
        (Land::Snow, 2) => deer(0x7a6452, 0x9a8674, true, step),
        (Land::Autumn, 0) => deer(0x9a5c30, 0x8a5028, true, step),
        // Foxes, white in the snow and red in autumn.
        (Land::Snow | Land::Autumn, 1 | 3) => {
            let (coat, tip) = if land == Land::Snow { (0xe4e8ec, 0xf8f8f8) } else { (0xd0642a, 0xf0e4d4) };
            let mut o = four(coat, coat, [0.13, 0.14, 0.30], 0.22, (0.14, 0.06, 0.14), step);
            ears(&mut o, (0.09, 0.69, 0.34), [0.035, 0.06, 0.02], coat);
            o.push(part([0.0, 0.40, -0.44], [0.08, 0.08, 0.16], coat));
            o.push(part([0.0, 0.40, -0.65], [0.06, 0.06, 0.06], tip));
            o
        }
        (Land::Autumn, 2) => {
            // A turkey with its tail spread.
            let mut o = four(0x5a3a24, 0x8a5a34, [0.19, 0.19, 0.22], 0.22, (0.30, 0.02, 0.09), step);
            o.push(part([0.0, 0.62, -0.24], [0.36, 0.30, 0.03], 0x8a4a24));
            o.push(part([0.0, 0.62, -0.27], [0.42, 0.36, 0.02], 0xd8a058));
            o.push(part([0.0, 0.60, 0.33], [0.03, 0.07, 0.03], 0xc83228));
            o
        }
        _ => {
            // A hedgehog.
            let mut o = four(0x5a4838, 0xc8a888, [0.17, 0.15, 0.22], 0.06, (-0.05, 0.03, 0.09), step);
            o.push(part([0.0, 0.35, -0.02], [0.11, 0.05, 0.16], 0x463828));
            o
        }
    };
    (o, reach)
}

fn deer(coat: u32, skin: u32, antlers: bool, step: f32) -> Vec<Part> {
    let mut o = four(coat, skin, [0.22, 0.24, 0.48], 0.72, (0.50, 0.14, 0.15), step);
    o.push(part([0.0, 1.22, 0.50], [0.09, 0.26, 0.10], coat));
    o.push(part([0.0, 1.06, -0.50], [0.07, 0.09, 0.05], 0xf0e8dc));
    if antlers {
        for x in [-1.0, 1.0] {
            o.push(part([0.13 * x, 1.80, 0.56], [0.025, 0.20, 0.025], 0xd8c4a0));
            o.push(part([0.24 * x, 1.84, 0.56], [0.10, 0.025, 0.025], 0xd8c4a0));
            o.push(part([0.32 * x, 1.93, 0.56], [0.025, 0.10, 0.025], 0xd8c4a0));
        }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_land_passes_into_the_next() {
        let mut met = vec![];
        for s in -200..1600 {
            let (i, p, j, _, k) = border(s as f32, 30.0);
            assert!((0.0..=1.0).contains(&p) && (0.0..=0.5).contains(&k), "{s}: {p} {k}");
            assert!(k == 0.0 || i != j);
            met.push(LANDS[i].0);
            // The light changes slowly, also over a border.
            let (a, b) = (Air::at(s as f32), Air::at(s as f32 + 1.0));
            for (a, b) in [(a.high, b.high), (a.low, b.low), (a.sun, b.sun), (a.shade, b.shade)] {
                assert!((0..3).all(|i| (a[i] - b[i]).abs() < 0.03), "the light jumps at {s}");
            }
            assert!((a.rain - b.rain).abs() < 0.03 && (a.snow - b.snow).abs() < 0.03);
        }
        met.dedup();
        assert!(met.len() >= 8 && met.windows(2).all(|w| w[0] != w[1]), "{met:?}");
    }

    #[test]
    fn everyone_stands_on_the_ground() {
        for (land, _) in LANDS {
            for q in 0..400u32 {
                let q = q.wrapping_mul(0x9e37_79b9) >> 3;
                for (parts, reach) in [person(land, q, 0.1), beast(land, q, 0.1)] {
                    let low = parts.iter().map(|p| p.mid[1] - p.half[1]).fold(9.0, f32::min);
                    assert!(low.abs() < 0.05, "{land:?} {q}: {low}");
                    for p in &parts {
                        let far = (0..3).map(|i| (p.mid[i] - [0.0, 0.9, 0.0][i]).abs() + p.half[i]).map(|v| v * v).sum::<f32>().sqrt();
                        assert!(far < reach * 1.25, "{land:?} {q} reaches {far}");
                    }
                }
            }
        }
    }
}
