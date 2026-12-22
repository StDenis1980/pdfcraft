//! The CMYK output condition a PDF/A file with CMYK colour needs (6.2.3, 6.2.4.3).
//!
//! Only the person can say which press the colours are meant for, so [`convert`](crate::convert)
//! adds one only when it is given a profile: a file of their own, or the generic coated profile
//! built into craft-cms, which is a stand-in and not a measured press characterisation.

use craft_cms_v2::profile::{ColorSpace, Profile, ProfileClass};

/// An ICC profile for a PDF/A output intent, checked to be a CMYK output profile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CmykIntent {
    pub(crate) profile: Vec<u8>,
    pub(crate) identifier: String,
    pub(crate) info: String,
}

impl CmykIntent {
    /// The generic coated CMYK profile built into the app (SWOP-like; not a measured press).
    pub fn generic_coated() -> Self {
        let p = craft_cms_v2::builtin::Builtin::CoatedCmyk.profile();
        Self { profile: p.to_bytes().as_ref().clone(), identifier: "Custom".into(), info: p.description.clone() }
    }

    /// An ICC profile file's bytes. Refused unless it is a CMYK output (printer) profile, version
    /// 2 or 4, which is what a PDF/A output intent allows (ISO 19005-2, 6.2.3).
    pub fn from_profile(bytes: Vec<u8>) -> Result<Self, String> {
        let p = Profile::parse(&bytes).map_err(|e| format!("the file is not a readable ICC profile: {e}"))?;
        if p.color_space != ColorSpace::Cmyk {
            return Err("the profile is not a CMYK profile".into());
        }
        if p.class != ProfileClass::Output {
            return Err("the profile is not an output (printer) profile".into());
        }
        if !matches!(p.version.0, 2 | 4) {
            return Err("only ICC version 2 and 4 profiles are allowed in a PDF/A output intent".into());
        }
        let info = if p.description.trim().is_empty() { "CMYK output profile".to_string() } else { p.description.clone() };
        Ok(Self { profile: bytes, identifier: "Custom".into(), info })
    }

    /// The profile's description, as the output intent names it.
    pub fn description(&self) -> &str {
        &self.info
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_generic_profile_and_a_file_of_it_are_accepted_and_an_rgb_profile_is_not() {
        let generic = CmykIntent::generic_coated();
        assert_eq!(CmykIntent::from_profile(generic.profile.clone()).unwrap().profile, generic.profile);
        assert!(CmykIntent::from_profile(crate::icc::srgb()).unwrap_err().contains("CMYK"));
        assert!(CmykIntent::from_profile(vec![0; 10]).is_err());
    }
}
