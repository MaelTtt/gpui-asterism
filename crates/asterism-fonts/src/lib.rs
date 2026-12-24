#![doc = include_str!("../README.md")]
#![no_std]
#![forbid(unsafe_code)]

/// A font family.
#[derive(Clone, Copy, Debug)]
pub struct Family {
    /// The name a CSS `font-family` list has for it.
    pub name: &'static str,
    /// Its files, a weight each, regular first, then those of its italics if
    /// it has any.
    pub files: &'static [&'static [u8]],
    /// For a family whose letters change with their size, what takes its
    /// place at each size, smallest first. Its files then hold these
    /// families only, and none under `name`.
    pub cuts: &'static [Cut],
}

/// A family drawn for one text size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cut {
    /// The font size, in CSS pixels.
    pub size: f32,
    /// The family's name in its files.
    pub name: &'static str,
}

/// How wide a family's characters are, in ems.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CharWidths {
    /// The average over its characters.
    pub average: f32,
    /// A box that holds any of them.
    pub widest: f32,
}

impl Family {
    /// The name to ask a text system for to draw text of this size.
    #[must_use]
    pub fn cut(&self, size: f32) -> &'static str {
        self.nearest_cut(size)
            .map_or(self.name, |(_, cut)| cut.name)
    }

    fn nearest_cut(&self, size: f32) -> Option<(usize, &Cut)> {
        self.cuts
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| (a.size - size).abs().total_cmp(&(b.size - size).abs()))
    }

    /// The widths its regular weight states for its characters, for text of
    /// this size. Browsers size a text input nothing else sizes by them.
    ///
    /// They are those of the Latin file a theme package ships. The files
    /// here hold the other scripts too, whose characters change both.
    #[must_use]
    pub fn char_widths(&self, size: f32) -> Option<CharWidths> {
        if let Some((_, average, widest)) = LATIN_WIDTHS
            .iter()
            .copied()
            .find(|(name, ..)| *name == self.name)
        {
            return Some(CharWidths { average, widest });
        }
        // Each cut has as many files, its regular first.
        let regular = self
            .nearest_cut(size)
            .map_or(0, |(ix, _)| ix * (self.files.len() / self.cuts.len()));
        let file = self.files.get(regular)?;
        let (head, os2) = (table(file, b"head")?, table(file, b"OS/2")?);
        let em = f32::from(u16::from_be_bytes(bytes(head, 18)?));
        let [left, right] = [bytes(head, 36)?, bytes(head, 40)?].map(i16::from_be_bytes);
        Some(CharWidths {
            average: f32::from(i16::from_be_bytes(bytes(os2, 2)?)) / em,
            widest: (f32::from(right) - f32::from(left)) / em,
        })
    }
}

/// The average and the widest character, in ems, of the `latin-400` files in
/// the theme packages' `fonts`: `OS/2`'s `xAvgCharWidth`, and `head`'s `xMax`
/// less its `xMin`. Fraunces' is a variable font, read at each cut's size
/// from the files here instead.
const LATIN_WIDTHS: &[(&str, f32, f32)] = &[
    ("Albert Sans", 0.54, 1.272),
    ("Crimson Text", 0.534_179_7, 1.698_242_2),
    ("DM Sans", 0.54, 1.084),
    ("Figtree", 0.523, 1.273),
    ("Fustat", 0.512, 1.245),
    ("JetBrains Mono", 0.6, 2.335),
    ("Manufacturing Consent", 0.481_666_66, 1.321_666_7),
    ("Montserrat", 0.564, 1.259),
    ("Outfit", 0.568, 3.742),
    ("Playwrite US Trad", 0.681, 2.264),
    ("Poppins", 0.851, 3.098),
    ("Sarina", 0.850_585_94, 2.082_519_5),
    ("UnifrakturMaguntia", 0.518_554_7, 1.559_082),
];

fn bytes<const N: usize>(data: &[u8], at: usize) -> Option<[u8; N]> {
    data.get(at..)?.first_chunk().copied()
}

/// A table of a TrueType file.
fn table<'a>(file: &'a [u8], tag: &[u8; 4]) -> Option<&'a [u8]> {
    let count = u16::from_be_bytes(bytes(file, 4)?);
    let (records, _) = file.get(12..)?.as_chunks::<16>();
    let mut records = records.iter().take(count.into());
    let record = records.find(|record| record.starts_with(tag))?;
    let start = usize::try_from(u32::from_be_bytes(bytes(record, 8)?)).ok()?;
    let length = usize::try_from(u32::from_be_bytes(bytes(record, 12)?)).ok()?;
    file.get(start..start.checked_add(length)?)
}

/// The family of this name, if it is one of Astryx's. Names match exactly.
#[must_use]
pub fn family(name: &str) -> Option<&'static Family> {
    FAMILIES.iter().find(|family| family.name == name)
}

/// The family this is a [cut](Family::cuts) of.
#[must_use]
pub fn family_of_cut(name: &str) -> Option<&'static Family> {
    FAMILIES
        .iter()
        .find(|family| family.cuts.iter().any(|cut| cut.name == name))
}

/// The files that hold a family or a [cut](Family::cuts) of one, a weight
/// each.
#[must_use]
pub fn files(name: &str) -> Option<&'static [&'static [u8]]> {
    if let Some(family) = family(name) {
        return Some(family.files);
    }
    let family = family_of_cut(name)?;
    // Each cut has as many.
    let mut cuts = family.files.chunks(family.files.len() / family.cuts.len());
    cuts.nth(family.cuts.iter().position(|cut| cut.name == name)?)
}

macro_rules! files {
    ($directory:literal: $($file:literal)*) => {
        &[$(include_bytes!(concat!("../fonts/", $directory, "/", $file, ".ttf"))),*]
    };
}

/// Every family, by name. Written by hand after `tools/fonts/fetch.py`; a
/// test compares the two.
pub static FAMILIES: &[Family] = &[
    Family {
        name: "Albert Sans",
        files: files!("albert-sans":
            "AlbertSans-Regular" "AlbertSans-Medium" "AlbertSans-SemiBold" "AlbertSans-Bold"
            "AlbertSans-Italic" "AlbertSans-MediumItalic" "AlbertSans-SemiBoldItalic"
            "AlbertSans-BoldItalic"),
        cuts: &[],
    },
    Family {
        name: "Crimson Text",
        files: files!("crimson-text":
            "CrimsonText-Regular" "CrimsonText-SemiBold" "CrimsonText-Bold"),
        cuts: &[],
    },
    Family {
        name: "DM Sans",
        files: files!("dm-sans":
            "DMSans-Regular" "DMSans-Medium" "DMSans-SemiBold" "DMSans-Bold"
            "DMSans-Italic" "DMSans-MediumItalic" "DMSans-SemiBoldItalic" "DMSans-BoldItalic"),
        cuts: &[],
    },
    Family {
        name: "Figtree",
        files: files!("figtree":
            "Figtree-Regular" "Figtree-Medium" "Figtree-SemiBold" "Figtree-Bold"
            "Figtree-Italic" "Figtree-MediumItalic" "Figtree-SemiBoldItalic" "Figtree-BoldItalic"),
        cuts: &[],
    },
    Family {
        name: "Fraunces",
        files: files!("fraunces":
            "Fraunces10pt-Regular" "Fraunces10pt-Medium" "Fraunces10pt-SemiBold" "Fraunces10pt-Bold"
            "Fraunces12pt-Regular" "Fraunces12pt-Medium" "Fraunces12pt-SemiBold" "Fraunces12pt-Bold"
            "Fraunces14pt-Regular" "Fraunces14pt-Medium" "Fraunces14pt-SemiBold" "Fraunces14pt-Bold"
            "Fraunces17pt-Regular" "Fraunces17pt-Medium" "Fraunces17pt-SemiBold" "Fraunces17pt-Bold"
            "Fraunces20pt-Regular" "Fraunces20pt-Medium" "Fraunces20pt-SemiBold" "Fraunces20pt-Bold"
            "Fraunces24pt-Regular" "Fraunces24pt-Medium" "Fraunces24pt-SemiBold" "Fraunces24pt-Bold"
            "Fraunces29pt-Regular" "Fraunces29pt-Medium" "Fraunces29pt-SemiBold" "Fraunces29pt-Bold"
            "Fraunces35pt-Regular" "Fraunces35pt-Medium" "Fraunces35pt-SemiBold" "Fraunces35pt-Bold"
            "Fraunces42pt-Regular" "Fraunces42pt-Medium" "Fraunces42pt-SemiBold" "Fraunces42pt-Bold"),
        cuts: &[
            Cut {
                size: 10.0,
                name: "Fraunces 10pt",
            },
            Cut {
                size: 12.0,
                name: "Fraunces 12pt",
            },
            Cut {
                size: 14.0,
                name: "Fraunces 14pt",
            },
            Cut {
                size: 17.0,
                name: "Fraunces 17pt",
            },
            Cut {
                size: 20.0,
                name: "Fraunces 20pt",
            },
            Cut {
                size: 24.0,
                name: "Fraunces 24pt",
            },
            Cut {
                size: 29.0,
                name: "Fraunces 29pt",
            },
            Cut {
                size: 35.0,
                name: "Fraunces 35pt",
            },
            Cut {
                size: 42.0,
                name: "Fraunces 42pt",
            },
        ],
    },
    Family {
        name: "Fustat",
        files: files!("fustat":
            "Fustat-Regular" "Fustat-Medium" "Fustat-SemiBold" "Fustat-Bold"
            "Fustat-Italic" "Fustat-MediumItalic" "Fustat-SemiBoldItalic" "Fustat-BoldItalic"),
        cuts: &[],
    },
    Family {
        name: "JetBrains Mono",
        files: files!("jetbrains-mono":
            "JetBrainsMono-Regular" "JetBrainsMono-Medium" "JetBrainsMono-SemiBold"
            "JetBrainsMono-Bold"),
        cuts: &[],
    },
    Family {
        name: "Manufacturing Consent",
        files: files!("manufacturing-consent": "ManufacturingConsent-Regular"),
        cuts: &[],
    },
    Family {
        name: "Montserrat",
        files: files!("montserrat":
            "Montserrat-Regular" "Montserrat-Medium" "Montserrat-SemiBold" "Montserrat-Bold"),
        cuts: &[],
    },
    Family {
        name: "Outfit",
        files: files!("outfit":
            "Outfit-Regular" "Outfit-Medium" "Outfit-SemiBold" "Outfit-Bold"
            "Outfit-Italic" "Outfit-MediumItalic" "Outfit-SemiBoldItalic" "Outfit-BoldItalic"),
        cuts: &[],
    },
    Family {
        name: "Playwrite US Trad",
        files: files!("playwrite-us-trad": "PlaywriteUSTrad-Regular" "PlaywriteUSTrad-Bold"),
        cuts: &[],
    },
    Family {
        name: "Poppins",
        files: files!("poppins":
            "Poppins-Regular" "Poppins-Medium" "Poppins-SemiBold" "Poppins-Bold"
            "Poppins-Italic" "Poppins-MediumItalic" "Poppins-SemiBoldItalic" "Poppins-BoldItalic"),
        cuts: &[],
    },
    Family {
        name: "Sarina",
        files: files!("sarina": "Sarina-Regular"),
        cuts: &[],
    },
    Family {
        name: "UnifrakturMaguntia",
        files: files!("unifrakturmaguntia": "UnifrakturMaguntia-Regular"),
        cuts: &[],
    },
];

#[cfg(test)]
mod tests {
    extern crate std;

    use std::{collections::BTreeSet, fs, path::Path, vec::Vec};

    use super::*;

    #[test]
    fn every_font_file_is_in_a_family_once() {
        let fonts = Path::new(env!("CARGO_MANIFEST_DIR")).join("fonts");
        let mut on_disk = Vec::new();
        for directory in fs::read_dir(fonts).unwrap() {
            let directory = directory.unwrap().path();
            assert!(
                directory.join("OFL.txt").exists(),
                "{} has no license",
                directory.display()
            );
            for file in fs::read_dir(directory).unwrap() {
                let file = file.unwrap().path();
                if file.extension().is_some_and(|e| e == "ttf") {
                    on_disk.push(fs::read(file).unwrap());
                }
            }
        }
        let bundled: Vec<&[u8]> = FAMILIES.iter().flat_map(|f| f.files).copied().collect();
        assert_eq!(bundled.len(), on_disk.len());
        let bundled: BTreeSet<&[u8]> = bundled.into_iter().collect();
        assert_eq!(bundled.len(), on_disk.len(), "a file is listed twice");
        assert!(on_disk.iter().all(|file| bundled.contains(&file[..])));
    }

    #[test]
    fn every_family_states_its_character_widths() {
        for family in FAMILIES {
            for size in [8.0, 16.0, 96.0] {
                let widths = family.char_widths(size).unwrap();
                assert!(
                    (0.3..1.0).contains(&widths.average) && (1.0..5.0).contains(&widths.widest),
                    "{}: {widths:?}",
                    family.name
                );
            }
        }
        // 14px Poppins characters are 11.9px wide on average, and none is
        // wider than 43.4px.
        let poppins = family("Poppins").unwrap().char_widths(14.0).unwrap();
        assert!((poppins.average * 14.0 - 11.914).abs() < 0.001);
        assert!((poppins.widest * 14.0 - 43.372).abs() < 0.001);
        // Fustat's Arabic is wider than its Latin, and is not counted.
        let fustat = family("Fustat").unwrap().char_widths(16.0).unwrap();
        assert!((fustat.average - 0.512).abs() < 0.001);
        assert!((fustat.widest - 1.245).abs() < 0.001);
        for (name, ..) in LATIN_WIDTHS {
            assert!(family(name).is_some(), "{name}");
        }
        // A cut's own: letters drawn for small text are wider.
        let fraunces = family("Fraunces").unwrap();
        let average = |size| fraunces.char_widths(size).unwrap().average;
        assert!((average(10.0) - 0.577).abs() < 0.001);
        assert!((average(42.0) - 0.5615).abs() < 0.001);
    }

    #[test]
    fn a_size_picks_the_nearest_cut() {
        let fraunces = family("Fraunces").unwrap();
        assert_eq!(fraunces.cut(24.0), "Fraunces 24pt");
        assert_eq!(fraunces.cut(25.0), "Fraunces 24pt");
        assert_eq!(fraunces.cut(96.0), "Fraunces 42pt");
        assert_eq!(
            family_of_cut("Fraunces 24pt").unwrap().cut(8.0),
            "Fraunces 10pt"
        );
        assert_eq!(family("Figtree").unwrap().cut(24.0), "Figtree");
        assert!(family_of_cut("Figtree").is_none());
        assert!(family("figtree").is_none());
    }

    #[test]
    fn a_cut_has_files_of_its_own() {
        let fraunces = family("Fraunces").unwrap();
        assert_eq!(files("Fraunces").unwrap(), fraunces.files);
        assert_eq!(files("Fraunces 10pt").unwrap(), &fraunces.files[..4]);
        assert_eq!(files("Fraunces 42pt").unwrap(), &fraunces.files[32..]);
        assert_eq!(files("Sarina").unwrap().len(), 1);
        assert!(files("Fraunces 11pt").is_none());
    }
}
