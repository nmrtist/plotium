//! Analysis layer for plotium: detection, quantitative extraction, fitting, and
//! scientific parameter estimation over processed data.

pub mod afm_hertz;
pub mod afm_hertz_suggestion;
pub mod afm_region;
pub mod alignment;
pub mod craft;
pub mod diffusion;
pub mod electrophysiology;
pub mod fit;
pub mod fit_model;
pub mod ilt;
pub mod integrate_2d;
pub mod lineshape;
pub mod mass_spec;
pub mod models;
pub mod multiplet;
pub mod nmr_background;
pub mod peaks;
mod pseudo2d_impl;
pub mod relaxation;
pub mod robust;
pub mod series;
mod series_reduce;
pub mod stack;
pub mod statistics;
pub mod symmetry;
pub mod xps;

pub use stack::SpectrumStack;

pub mod diffusion_encoding;

pub mod column_diagnostics;

#[cfg(test)]
mod column_diagnostics_tests;
