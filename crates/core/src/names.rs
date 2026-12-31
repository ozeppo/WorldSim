//! Invented, easy to pronounce names that belong to no real country.
//! People share a family name down the generations.

use crate::rng::Rng;

pub const FEMALE: [&str; 40] = ["Aela", "Ani", "Aru", "Bela", "Cira", "Dala", "Dena", "Eli", "Eria", "Fena", "Gala", "Hana", "Ila", "Ina", "Isa", "Kaya", "Kira", "Lani", "Lea", "Lio", "Luma", "Mai", "Mara", "Mira", "Naya", "Neri", "Nola", "Oria", "Rae", "Rena", "Runa", "Sela", "Shae", "Sola", "Tala", "Tia", "Uma", "Vela", "Yuna", "Zia"];
pub const MALE: [&str; 40] = ["Abo", "Aren", "Aro", "Bao", "Brin", "Cael", "Dain", "Daro", "Edo", "Eron", "Fen", "Garo", "Hale", "Ivo", "Jaro", "Joren", "Kael", "Kato", "Kem", "Ko", "Lorn", "Maro", "Milo", "Naro", "Niko", "Odo", "Oren", "Pax", "Rian", "Ren", "Rook", "Sami", "Sorn", "Taro", "Teo", "Toren", "Ugo", "Varo", "Wen", "Zane"];
const F1: [&str; 26] = ["Ab", "Al", "Bar", "Bel", "Cor", "Dar", "Den", "El", "Fal", "Gan", "Har", "Ir", "Jun", "Kal", "Kor", "Lum", "Mar", "Nam", "Or", "Pel", "Ran", "Sar", "Tam", "Ul", "Ven", "Zor"];
const F2: [&str; 18] = ["ado", "ai", "an", "ari", "ath", "eki", "ell", "en", "ero", "iko", "im", "ion", "oa", "olo", "ono", "or", "uma", "une"];
const S1: [&str; 30] = ["Ama", "Aro", "Bela", "Cala", "Dora", "Ela", "Fara", "Gala", "Hara", "Ila", "Jora", "Kela", "Kora", "Lora", "Luna", "Mara", "Mela", "Mira", "Nara", "Ora", "Pala", "Rana", "Rova", "Sela", "Sora", "Tala", "Tora", "Ula", "Vela", "Zara"];
const S2: [&str; 20] = ["ban", "bay", "dor", "dun", "fell", "ford", "gate", "hal", "ka", "lin", "mar", "mere", "mont", "nor", "port", "ris", "ston", "tan", "vale", "wen"];
const N1: [&str; 20] = ["Aur", "Bel", "Cor", "Dra", "Esk", "Fal", "Gar", "Hel", "Ist", "Kar", "Lor", "Mar", "Nor", "Or", "Pel", "Ros", "Sar", "Tyr", "Val", "Zem"];
const N2: [&str; 12] = ["ane", "onia", "enth", "ovar", "aris", "andor", "ess", "uria", "ora", "avin", "eth", "alia"];

const T1: [&str; 20] = ["Ash", "Bri", "Che", "Dru", "Eshi", "Fara", "Ghe", "Hai", "Ixi", "Jele", "Kho", "Lami", "Mbe", "Nuri", "Oshi", "Quen", "Rhe", "Suli", "Tzi", "Yoru"];
const T2: [&str; 14] = ["ba", "da", "ghan", "ili", "ka", "lo", "mai", "ni", "qi", "ri", "sha", "ti", "wa", "zi"];
const C1: [&str; 20] = ["Aman", "Bhel", "Cyr", "Dham", "Eno", "Fir", "Gno", "Hesh", "Isha", "Jov", "Khem", "Lum", "Myr", "Nam", "Ohm", "Pra", "Sho", "Thal", "Vash", "Zer"];
const C2: [&str; 12] = ["anism", "arism", "ayism", "enism", "etism", "idism", "ielism", "oism", "onism", "orism", "umism", "urism"];

fn unique(rng: &mut Rng, a: &[&str], b: &[&str], used: &mut dyn FnMut(&str) -> bool) -> String {
    let mut name = String::new();
    for _ in 0..60 {
        name = format!("{}{}", a[rng.below(a.len())], b[rng.below(b.len())]);
        if !used(&name) { return name; }
    }
    let mut k = 2;
    while used(&format!("{name} {k}")) { k += 1; }
    format!("{name} {k}")
}
pub fn family(rng: &mut Rng, used: &mut dyn FnMut(&str) -> bool) -> String { unique(rng, &F1, &F2, used) }
pub fn settlement(rng: &mut Rng, used: &mut dyn FnMut(&str) -> bool) -> String { unique(rng, &S1, &S2, used) }
pub fn tongue(rng: &mut Rng, used: &mut dyn FnMut(&str) -> bool) -> String { unique(rng, &T1, &T2, used) }
pub fn creed(rng: &mut Rng, used: &mut dyn FnMut(&str) -> bool) -> String { unique(rng, &C1, &C2, used) }
pub fn nation(rng: &mut Rng, used: &mut dyn FnMut(&str) -> bool) -> String { unique(rng, &N1, &N2, used) }
