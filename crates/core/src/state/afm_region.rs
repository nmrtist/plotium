use super::{AfmDataset, Dataset, DatasetId, PlotiumApp};
use plotium_analysis::afm_region::{ModulusRegion, modulus_region};
use plotium_io::{AfmImageChannel, nanoscope::registered_image_grids};

pub struct AfmModulusRegion {
    pub source: DatasetId,
    pub vertices: Vec<[f64; 2]>,
    pub result: Option<ModulusRegion>,
    pub filter: bool,
    pub error: Option<String>,
}

pub struct AfmModulusMaps<'a> {
    pub height: &'a AfmImageChannel,
    pub modulus: &'a AfmImageChannel,
}

impl AfmDataset {
    pub fn modulus_maps(&self) -> Result<AfmModulusMaps<'_>, &'static str> {
        let find = |name: &str| {
            self.data
                .images
                .iter()
                .find(|image| image.name.eq_ignore_ascii_case(name))
        };
        let height = find("Height").ok_or("Open an AFM dataset with a Height channel.")?;
        let modulus = find("DMTModulus").ok_or("Open an AFM dataset with a DMTModulus channel.")?;
        if !registered_image_grids(height, modulus)
            || [height, modulus].into_iter().any(|image| {
                image.width == 0
                    || image.height == 0
                    || image.width.checked_mul(image.height) != Some(image.raw.len())
            })
        {
            return Err("Select Height and DMTModulus channels with matching scan geometry.");
        }
        if !matches!(modulus.scale.unit.as_str(), "Pa" | "kPa" | "MPa" | "GPa")
            || !modulus.scale.multiplier.is_finite()
            || modulus.scale.multiplier <= 0.0
            || !modulus.scale.offset.is_finite()
        {
            return Err("Open a DMTModulus map with a usable calibration.");
        }
        Ok(AfmModulusMaps { height, modulus })
    }
}

impl PlotiumApp {
    pub fn afm_modulus_maps(&self, source: DatasetId) -> Result<AfmModulusMaps<'_>, &'static str> {
        self.doc
            .dataset_by_id(source)
            .and_then(Dataset::as_afm)
            .ok_or("Select an AFM dataset with Height and DMTModulus channels.")?
            .modulus_maps()
    }

    pub fn calculate_afm_modulus_region(&mut self) -> Result<(), String> {
        let task = self
            .session
            .ui
            .afm_modulus_region
            .as_ref()
            .ok_or("Open Modulus Region first.")?;
        let channel = self.afm_modulus_maps(task.source)?.modulus;
        let result = modulus_region(
            [channel.width, channel.height],
            &task.vertices,
            &channel.raw,
            |code| channel.scale.apply(code),
        )
        .map_err(|error| error.to_string())?;
        let task = self
            .session
            .ui
            .afm_modulus_region
            .as_mut()
            .ok_or("Open Modulus Region first.")?;
        task.result = Some(result);
        task.error = None;
        Ok(())
    }
}
