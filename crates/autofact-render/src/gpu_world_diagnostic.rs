//! Destructive shader ablations for test-only attribution, NEVER a shipping quality mode.
//! A delta is an end-to-end intervention, not an additive component cost.
fn without_region(source: &str, begin: &str, end: &str) -> Result<String, String> {
    if source.matches(begin).count() != 1 || source.matches(end).count() != 1 {
        return Err("World diagnostic shader anchors changed".into());
    }
    let a = source.find(begin).unwrap();
    let b = source.find(end).unwrap();
    if a >= b {
        return Err("World diagnostic shader anchors reversed".into());
    }
    Ok(format!(
        "{}\n#if 0\n{}\n#endif\n{}",
        &source[..a],
        &source[a..b],
        &source[b..]
    ))
}
pub(super) fn from_env(reference: &str) -> Result<String, String> {
    let mode = std::env::var("AUTOFACT_WORLD_DIAGNOSTIC").unwrap_or_else(|_| "reference".into());
    if mode != "reference" && std::env::var_os("AUTOFACT_WORLD_AUDIT").is_none() {
        return Err("World shader interventions require AUTOFACT_WORLD_AUDIT".into());
    }
    source(reference, &mode)
}
fn source(reference: &str, mode: &str) -> Result<String, String> {
    match mode {
        "reference" => Ok(reference.to_owned()),
        "materials_off" => without_region(
            reference,
            "    if (N.z > 0.90 && abs(vMat - 0.160)",
            "    // 3) Propiedades físicas PBR",
        ),
        "points_off" => without_region(
            reference,
            "    float pointBoost = mix(1.05, 2.35, night);",
            "    // Bruma relativa a la cámara",
        ),
        "pcf_off" => {
            let original = "float shadow = ndotl > 0.0 ? sampleShadowPCF(vShadowCoord, max(rawNdotL, 0.0)) : 1.0;";
            if reference.matches(original).count() != 1 {
                return Err("World PCF diagnostic anchor changed".into());
            }
            Ok(reference.replace(original, "float shadow = 1.0;"))
        }
        _ => Err(format!("Unknown test-only world diagnostic: {mode}")),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const SHADER: &str = include_str!("../shaders/mesh3d.frag.glsl");
    #[test]
    fn reference_is_byte_identical_and_modes_are_explicit() {
        assert_eq!(source(SHADER, "reference").unwrap(), SHADER);
        for mode in ["materials_off", "points_off", "pcf_off"] {
            let changed = source(SHADER, mode).unwrap();
            assert_ne!(changed, SHADER);
            assert!(changed.contains("void main()"));
            assert!(changed.contains("float surfaceDirt = 0.0;"));
            assert!(changed.contains("float exposedSteel = 0.0;"));
        }
        assert!(source(SHADER, "typo").is_err());
    }
    #[test]
    fn anchor_drift_is_an_error_not_a_silent_reference_run() {
        for mode in ["materials_off", "points_off", "pcf_off"] {
            assert!(source("void main() {}", mode).is_err());
        }
        assert!(without_region("end begin", "begin", "end").is_err());
        assert!(without_region("begin begin end", "begin", "end").is_err());
    }
}
