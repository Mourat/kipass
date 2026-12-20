//! The agents' database: a separate KDBX file that the owner edits in KiPass like any other.
//! AI agents open it with a long generated code (the "agents' code") and never see the main
//! database or its master password.

use crate::{CompositeKey, Database, Error};

/// A code with about 100 bits of chance, in letters and digits that are not mistaken for each other.
fn new_code() -> String {
    const ABC: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789";
    let picks: String = crate::crypto::random(20).iter().map(|b| ABC[*b as usize % ABC.len()] as char).collect();
    let parts: Vec<&str> = (0..4).map(|i| &picks[i * 5..i * 5 + 5]).collect();
    format!("kp-{}", parts.join("-"))
}

/// Makes an empty agents' database. Returns its file bytes and the code that opens it.
/// The code alone has enough chance that a slow key derivation adds nothing, so the cost is
/// kept low: agents open the file for every request.
pub fn create_agents_database() -> Result<(Vec<u8>, String), Error> {
    let code = new_code();
    let mut db = Database::new(4, "Agents");
    db.set_argon2_cost(1 << 20, 1);
    let bytes = db.to_checked_bytes(&CompositeKey::new(Some(&code), None)?)?;
    Ok((bytes, code))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn opens_fast_with_its_code_only() {
        let (bytes, code) = create_agents_database().unwrap();
        assert!(code.starts_with("kp-") && code.len() == 26);
        let key = CompositeKey::new(Some(&code), None).unwrap();
        let t = Instant::now();
        let db = Database::open(&bytes, &key).unwrap();
        let took = t.elapsed();
        eprintln!("open of the agents' database: {took:?}");
        assert_eq!(db.root_group().unwrap().name, "Agents");
        // Debug builds are slower, so the hard limit is only checked in release.
        assert!(took.as_millis() < if cfg!(debug_assertions) { 500 } else { 50 }, "{took:?}");
        assert!(Database::open(&bytes, &CompositeKey::new(Some("kp-wrong"), None).unwrap()).is_err());
        let slow = Database::new(4, "x").to_bytes(&key).unwrap();
        let t = Instant::now();
        Database::open(&slow, &key).unwrap();
        assert!(took < t.elapsed(), "not faster than a default database");
    }
}
