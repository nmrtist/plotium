---
title: Supported formats
description: File formats Plotium can import, by instrument and data type, with what each importer reads and its limits.
---

Plotium reads vendor NMR, LC–MS, XRD, XPS, XAS, AFM, and electrophysiology formats
directly, with no conversion step. For how to open files and follow an import,
see [Importing data](/guides/importing-data/).

## Overview

| Format | Extension | Notes |
| --- | --- | --- |
| JEOL Delta | `.jdf` | Raw and processed 1D/2D and parameter series; experimental support |
| Bruker TopSpin | `fid` / `ser` / `pdata` | Raw and processed 1D/2D; NUS support is experimental |
| Varian/Agilent VnmrJ | `.fid` directory | Raw 1D, 2D with `phase=[1,2]`, or a series varying one parameter |
| JCAMP-DX | `.dx` / `.jdx` / `.jcamp` | 1D frequency-domain NMR spectra |
| Waters MassLynx RAW | `.raw` directory | Validated low-resolution runs, including SQD2 data |
| SCIEX legacy WIFF | `.wiff` + `.wiff.scan` | Single- and multi-sample legacy runs; both files must remain together |
| mzML | `.mzML` | Centroided/profile spectra and TIC, BPC, SIM, or SRM chromatograms with 32-bit or 64-bit arrays |
| Rigaku powder XRD | `.rasx`, FI `.raw`, RAS_RAW `.txt` | Diffraction pattern, acquisition metadata, and attenuation when available |
| XAS scans | XDI, NSLS XDAC, labeled beamline columns (any extension) | Energy, detector channels, sample and edge metadata |
| Integrated XRD | `.xy`, `.xye`, `.chi`, `.dat` with an XRD header | pyFAI, Dioptas, GSAS and Fit2D patterns, with the wavelength and units from the header |
| VAMAS XPS | `.vms` | ISO 14976 `NORM` / `REGULAR` XPS blocks, including multiple measurement positions and regions |
| CasaXPS text | `.txt` | Structured eight-line export with raw spectrum, background, envelope, components, and fitted parameters |
| Bruker NanoScope AFM | `.spm` / `.pfc` | Images, force curves, force-volume and PeakForce Capture cubes |
| Axon Binary Format 2 | `.abf` | int16/float32, multiple channels and sweeps, embedded DAC/epoch stimuli |
| Tabular data | `.csv`, `.tsv`, `.txt`, `.xlsx` | Column types and empty cells preserved; one table per XLSX worksheet or Source Data panel |
| Origin project (experimental) | `.opj`, `.opju` | Worksheets from two verified OPJ profiles; graphs are not imported, and `.opju` is detection-only |
| Zip archive | `.zip` | An archived dataset folder |
| Plotium project | `.plotium` | Full project: data, processing, and layout; see [Plotium files](/reference/file-formats/) |

## NMR

Plotium supports 1D and 2D NMR, including series with a parameter axis.
Choose the input that matches the data you want to work with:

- **Bruker:** select an experiment directory for raw data, or a spectrum inside
  `pdata` for processed data. If a directory contains ambiguous candidates,
  select a specific file or processing directory. States 2D (`FnMODE=4`) is supported.
  Processed spectra retain the real and imaginary components present in the files.
- **JEOL:** select a `.jdf` file containing a supported raw or processed acquisition.
- **JCAMP-DX:** ordinary XYDATA spectra with one intensity per coordinate,
  version 5.00 or 5.01, are supported with Hz or ppm axes. LINK, NTUPLES, and
  peak tables are not supported.

Missing nucleus, frequency-reference, or digital-filter-delay information remains
unknown. Hz spectra can be displayed directly, but some analyses need additional
calibration. Raw data with unknown filter delay initially appears as an FID;
see [Group-delay correction](/guides/processing/#group-delay-correction) to view
an uncorrected spectrum, and [calibration requirements](/guides/processing/#check-calibration-before-analysis)
before choosing an analysis. Unknown coordinates or unsupported data arrangements
produce an import error or diagnostic.

JEOL and Bruker NUS support is experimental and does not cover every instrument
or acquisition setting. Check import diagnostics and compare results with a trusted
reference before relying on an unfamiliar acquisition type. If a 2D NUS
acquisition lacks its sampling table, see
[Supplying a missing NMR sampling table](/guides/importing-data/#supplying-a-missing-nmr-sampling-table).

DOSY, T1, and T2 experiments are detected automatically from the acquisition
parameters and get their own analysis tools; see
[Pseudo-2D analysis](/guides/pseudo-2d/) and
[DOSY diffusion analysis](/guides/dosy/). Missing diffusion parameters can be
supplied in the **DOSY** task card after import.

Saving a `.plotium` project retains the imported NMR components, sampling order,
source information, warnings, and processing settings. Reopening recomputes spectra
from the saved settings without requiring the original vendor files.

### Varian/Agilent VnmrJ

Choose **Open Folder…** and select the `.fid` directory, or choose **Open
File…** and select the `fid` file inside it. Keep the `fid` and `procpar` files
together in the same directory.

Supported acquisitions are raw 1D, a series varying one ungrouped parameter,
and 2D with `phase=[1,2]`. Samples may be big-endian 16-bit integers, 32-bit
integers, or 32-bit floating-point values. Grouped or multiple parameter
arrays, other phase orders, Varian NUS, more than two dimensions, and processed
spectra are unsupported. Import stops if the recorded dimensions or component
arrangement do not match the data.

## Mass spectrometry

All three LC–MS formats import into the same dataset and chart workflow. For
extracting spectra and ion chromatograms after import, see
[Mass spectrometry](/guides/mass-spectrometry/).

### Waters MassLynx RAW

Open or drop the `.raw` directory itself; its internal files are not treated as
separate datasets. Plotium imports its supported MS functions and optical
detector channels. Temperature, pressure, and other readable auxiliary channels
remain in the dataset but are not plotted by default.

Plotium supports the low-resolution MassLynx encoding validated with SQD2 runs.
If a required MS function uses another encoding, the import stops and
identifies the function and instrument. Unsupported optional or reference
functions produce an import warning when the rest of the run is readable.

### SCIEX legacy WIFF

Open or drop the `.wiff` file. Keep the paired file with `.scan` appended to
the full filename beside it, for example `sample.wiff` and
`sample.wiff.scan`; the `.wiff.scan` file is never imported as a separate
dataset. SCIEX Analyst, SCIEX OS, or ProteoWizard does not need to be installed.

Plotium imports native scan IDs, retention times, m/z and intensity arrays,
precursor details when available, polarity, instrument and acquisition-start
metadata, and a separate TIC for each of the 11 verified experiment slots.
Spectra are grouped into independent sample/experiment acquisition streams and
retain cycle order, including zero-TIC and empty DDA slots; experiments are not
merged or interpolated in time. Duplicate sample names remain separate and are
displayed with stable suffixes such as `yjs_10ppm #1` and `yjs_10ppm #2`.

Only the validated legacy layout is supported. Plotium rejects a missing
companion, an empty container, or an unrecognized WIFF layout rather than
creating a partial dataset. Encrypted or newer `.wiff2` and `.timeseries.data`
acquisitions are not supported; convert them to mzML before opening them in
Plotium.

### mzML

Open or drop a `.mzML` file. Spectra are grouped by MS level and polarity,
while each scan retains acquisition-function metadata such as its mzML
instrument configuration, preset scan configuration, and filter string when
present. Scan times recorded in seconds or minutes are displayed in minutes.
Plotium also imports file-supplied TIC, BPC, SIM, and SRM chromatograms,
including chromatogram-only acquisitions. Transition precursor/product m/z,
polarity, collision energy, and activation method are retained when present.

For MS2 and higher spectra, Plotium separately retains the precursor spectrum
reference, selected-ion m/z, selected-ion intensity and charge, isolation-window
target and offsets, collision energy, and activation method. This distinction
preserves DIA isolation targets even when a selected ion is not present. Plotium
stores one precursor and one selected ion per spectrum; an import warning
identifies spectra with additional values and states that only the first was
retained.

The importer accepts little-endian 32-bit and 64-bit floating-point m/z, time,
and intensity arrays with no compression or zlib compression. Numpress,
big-endian arrays, and spectra or chromatograms without their required arrays
stop the import with an error.

## XAS scans

Beamline files often use run numbers as extensions, such as `.000` or `.0001`, so
Plotium recognizes them by content: an XDI or XDAC header, or labeled columns
that name energy and either μ or I0 with It or a fluorescence signal. Other text
stays a table, and so does any `.csv` or `.tsv` file. In the open dialog, choose
**All files** for a run-number extension other than `.000`. Importing a folder
finds these files by content. Energy is converted to eV, rows are sorted by
energy, and the first row of a repeated energy is kept.

Transmission is used when the sample shows an edge step of at least 0.1;
otherwise fluorescence is used, then an absorption column from the file. The
import report lists rows that were dropped and any stage that could not run, and
the Data list shows the latest of these. The dataset offers normalized μ(E), μ(E), flattened μ(E), k-weighted
χ(k), |χ(R)|, and the reference channel, computed with Athena's default parameters using
the [Larch](https://xraypy.github.io/xraylarch/) algorithms. A scan that ends below k = 4 Å⁻¹ stops
at normalization.

Select the scan and choose **Processing** on the **Process** tab. The **XAS
Processing** card shows the signal channels, energy shift, E0, normalization
ranges, background, and Fourier transform, and lists anything the scan could not
complete. A new scan uses **Athena defaults**, a Hanning window from k = 3 Å⁻¹ to
2 Å⁻¹ before the end of the data; **Larch defaults** transform over k 0–20 Å⁻¹ with
a Kaiser-Bessel window. A scan with less than 300 eV of post-edge range gets its
normalization range from Larch automatically. The energy
button shifts the reference foil's edge to its tabulated value. It is unavailable
without a reference channel, when that channel shows no edge, or when it steps
more than 1 eV at its edge. A fixed E0 moves with the energy shift.

**Summary Figure** on the **Process** tab adds a double-column page with the XANES
around E0, k-weighted χ(k), and |χ(R)|. Each panel stays linked to the scan, but
the XANES range is set from E0 when the page is built. The data export writes the
μ(E), reference, normalized, flattened, background, χ(k), and |χ(R)| curves as
columns. Processing schemes and templates carry the XAS parameters, but not the
energy shift, a fixed E0, or the signal, which belong to each scan. A scan too short
for a scheme's post-edge or k range keeps its own.

Select two or more scans in the Data list and choose **Merge Scans** on the
**Process** tab to average them in μ(E) on the first scan's energies. Scans with a
usable reference foil are aligned on it first; a warning says when they were not,
and why. Only energies every scan covers are averaged, and scans of different
edges are refused. The merge is a new dataset with its own parameters that lists
its sources. It holds μ(E) as an absorption signal without a reference channel, so
calibrate the scans before merging.
**Stack** overlays scans or references, labeled by dataset.

Over MCP, `processing.inspect` also reports the columns, calibration, and three
checks: `e0_far_from_table`, `short_post_edge`, and `noisy_high_k`.

## Rigaku powder XRD

Open the `.rasx` file when it is available. Plotium reads the measured 2theta,
intensity, and attenuation columns together with the instrument name, X-ray
target, Kalpha1 wavelength, tube voltage/current, scan step, and scan speed.
The initial page is an XRD pattern. To process it, select the pattern and choose
**Processing** on the **Process** tab. The **XRD Processing** card that opens
provides optional SNIP background subtraction, Savitzky-Golay smoothing, and
normalization by maximum intensity or integrated area; these settings and the
original observations are saved in the Plotium project. The NMR pipeline steps in
[Processing pipeline](/guides/processing/) do not apply to XRD.

The **Axis** menu on the card shows the pattern against 2theta, Q, d spacing, or
the 2theta it would have at Cu K-alpha (1.540593 Å), to compare synchrotron data
with laboratory patterns. All but 2theta need a wavelength: enter one on the card
if the file has none. The data stays in 2theta, so processing is unaffected, and
reflections Cu K-alpha cannot reach are left out. Data export writes the displayed
axis. Spectrum arithmetic needs the pattern on 2theta, and patterns stack only on
the same axis: a manual x range or zoom follows the change, and a pattern switched inside
an existing stack raises a warning.

Rigaku `FI`-layout `.raw` files and profile `.txt` exports whose header identifies
`RAS_RAW` also open as XRD. The binary reader retains the scan ruler, intensity,
X-ray target, Kalpha1 wavelength, tube voltage/current, and scan speed. Other
`.raw` signatures are rejected explicitly because the extension is shared by
incompatible vendor formats. Other `.txt` files keep the normal table-import
preview, so a generic numeric table is not silently reclassified.

## Integrated XRD patterns

Text patterns from pyFAI, Dioptas, GSAS and Fit2D open as XRD. Plotium reads the
axis (`2th_deg`, `2th_rad`, `q_nm^-1`, `q_A^-1`) and wavelength from the column
line and header; a file with no header is read as 2theta with a warning. A pattern
on Q is stored in 2theta using that wavelength, so a Q file with no wavelength is
refused with a message saying what to add, and so is one on `r_mm` or `d_A`. A
header that names another quantity, such as `k chi` or `Energy I0 It`, keeps the
file out of XRD, and a `.dat` file must state its axis. Masked rows are skipped,
negative intensities are set to zero, and both are reported. Open
several files or a folder at once, then use **Stack** to overlay them.

## XPS

VAMAS `.vms` support is limited to content-signed ISO 14976 `NORM` /
`REGULAR` XPS blocks with regular energy rulers. One file remains one
experiment with stable measurement and region identities. Plotium retains native
energy, counts, CPS, photon energy, dwell time, sweeps, position, acquisition
conditions, and free metadata. Non-XPS blocks can be skipped with warnings only
when their declared block boundaries are trusted; malformed XPS payloads reject
the file. Ordinate extrema are metadata rather than data points, and ordinate
labels plus signal mode determine whether pulse counts are converted to CPS.

CasaXPS `.txt` files are recognized from their eight-line structured header,
not from the extension alone. Their source arrays and fitted parameters are
stored as an imported result. Other `.txt` files continue through table import.
See [XPS](/guides/xps/) for energy conversion, processing, and fitting.

## Bruker NanoScope AFM

Plotium imports NanoScope `.spm` images, force curves, and force-volume grids,
plus PeakForce Capture `.pfc` data cubes. Image channels plot as maps at the
recorded scan size, in the file's physical units, with the aspect ratio locked.
Force curves plot as separate Approach and Retract branches. When the
necessary metadata is available, Plotium shows **Relative Z (nm)**,
reconstructed from a linear ramp for standalone curves or a sinusoidal
ramp for PeakForce Capture. Relative Z represents piezo motion, not
tip-sample separation or indentation depth. If relative Z is unavailable,
the plot shows **Branch time (s)** calculated from the sample period, or
sample index when there is no sample period.

The vertical axis is force in nanonewtons only when Plotium can obtain
calibrated deflection and a valid cantilever spring constant from the file.
Without a usable spring constant, calibrated deflection is shown in
nanometres. If the signal cannot be converted to deflection, the plot keeps
the stored signal and unit.

For an empirical fit, use **Analyze → AFM Force Fit → Fit Approach** or
**Fit Retract**. The fit panel identifies the selected branch, its plotted
coordinates and units, and the calibration used or why the signal is not
shown as force. An empirical fit does not infer a contact point or calculate
a modulus.

To fit part of a branch, use **Analyze → Analysis Range** and drag across
the curve plot. The default model is **Linear**. **Run AFM Fit** overlays the
prediction within the fitted interval on the source plot without opening a
new page or sheet. The fitted points, parameters, and convergence status
stay with the plot when you save the project.

Clear **Overlay on source plot** to run a fit without changing what the plot
shows. After fitting, **Output** lets you toggle the overlay, duplicate the
plot with the fit, create a residual plot, or open a new sheet containing
observed, predicted, and residual values. **Zoom to Fit Range** magnifies
the fitted interval on the source plot.

Open the `.pfc` file to look for a same-name or matching AllImages `.spm`
in the same folder. Plotium checks the image grid against the force grid
and compares scan size, position, and direction when available. Folder
import loads a matched pair as one dataset. The default canvas places a
channel map beside the centre pixel’s force curve. If pairing fails, the
PFC data still opens and the import feedback shows the reason.

### Modulus region statistics

Select an AFM dataset with aligned **Height** and calibrated **DMTModulus**
maps, then open **Analyze → AFM Force Fit → Modulus Region**. Click at least
three vertices on Height and choose **Measure Region**. Plotium closes the
polygon and measures the calibrated DMTModulus values at pixel centres
inside it. Both maps show the same polygon. The table lists the valid
pixel count, median, interquartile range (IQR), and mean in the channel’s
unit. These statistics use the instrument’s imported DMTModulus map.

Non-finite and non-positive modulus values are automatically excluded and
marked in pink. Turn on **Exclude log-IQR outliers** to also exclude values
outside the quartile fences (1.5 × IQR in log space). Excluded outliers
appear in amber on both maps, and the table shows the before and after
statistics. Plotium counts upper integer codes separately and applies the
same statistical rule to their calibrated values.

### Spherical Hertz fit

Select a force curve with **Relative Z (nm)** and **Force (nN)**. Open
**Analyze → AFM Force Fit → Hertz Fit** to fit the Approach branch. This
requires calibrated deflection and a valid cantilever spring constant from the
file, which Plotium uses automatically. **Probe radius (nm)** starts with the
tip radius from the NanoScope header when available. Edit the value or enter a
verified spherical tip radius if the field is empty.

When you select another AFM force curve, the open Hertz Fit panel uses the new
curve's calibration and starts with fresh fit inputs.

Hertz fitting is unavailable for PeakForce Capture (`.pfc`); its loading branch
has not been verified for this fit.

For **Manual Contact Hertz** with a **Relative Z (nm)** window and the
minimum force reference set to **Off (corrected zero)**, you can select
**Suggest Hertz Inputs** to review a candidate contact point, baseline, and
fit window once **Probe radius (nm)** has a valid value.
The **Approach preview** shows these candidates with dashed
markers, separate from the current inputs. Select **Use Suggested Inputs**
to fill the fields; you can still edit them before selecting
**Calculate Hertz Fit**. A suggestion neither calculates a modulus nor
establishes that Hertz is appropriate. If there is no clear force onset,
the trace is noisy or irregular, or too few suitable shallow-indentation
points are available, continue with manual selection. To set up this fit manually,
follow the steps below.

1. Set **Contact Z (nm)** where contact begins, either by typing the value or
   clicking the nearest sample in the **Approach preview**.
2. Set **Baseline Z (nm)** wholly before contact (larger relative Z), and
   **Fit Z (nm)** wholly on the compressive side (smaller relative Z). Each
   interval needs at least three samples spanning distinct Z values. To copy
   an interval from the source plot, drag a range with **Analyze → Analysis Range**, then use the
   **Use source plot selection** button beside the corresponding interval.
   Check both intervals and the contact point in the preview.
3. Select **Calculate Hertz Fit**. Plotium subtracts a linear baseline fitted
   before contact, then subtracts the cantilever deflection from the piezo
   travel since contact to obtain indentation. Every fitted point must have
   positive corrected force and indentation.
4. Inspect the corrected force versus indentation, fitted curve, and
   residuals. The reported reduced modulus, **E\*** in MPa, is not the
   sample's Young's modulus. Contact sensitivity repeats the fit after
   shifting contact by about one local sample spacing in both directions
   while keeping the intervals fixed. It is not a confidence interval; either
   shifted fit may be unavailable.
5. Use **Create Hertz Data Sheet** to keep the fitted values and their inputs
   when you save the project.

Choose **Linearized Hertz** to fit without entering Contact Z. The fit uses a
free intercept in the transformed force versus displacement regression. The
result reports indentation from the fitted extrapolated zero.

Either method supports **Relative Z (nm)**, **Force (nN)**, and **Force (%)**
windows. Force windows use baseline-corrected force. The percentage scale runs
from the reference force at 0% to the approach-branch peak at 100%. The
preview shows the force thresholds and highlights the samples used in the fit.

If automatic reference detection finds no positive local slope, select
**Manual value** and enter the reference force in nN.

Use spherical Hertz for shallow elastic contact with negligible adhesion and
substrate influence. Strong adhesion, thin samples, deep indentation relative
to tip radius, or rate-dependent behavior can make the result unsuitable even
when the residuals are small. See [Dimitriadis et al. on finite thickness and
contact-point sensitivity](https://doi.org/10.1016/S0006-3495%2802%2975620-8).

### Batch Young’s modulus fitting

In the Data browser, multi-select single-point NanoScope `.spm` force curves
and open **Analyze → AFM Force Fit → Batch Hertz Fit**. Choose a representative
curve, enter a baseline interval on its noncontact side and a force percentage
window, and select **Preview Fit**. Plotium uses the Approach branch and
linearized spherical Hertz with a fitted extrapolated zero. The force scale
runs from the selected reference to the baseline-corrected approach peak.
Leave the probe radius and Poisson ratio blank to use each file’s values.
Plotium reports the reduced modulus and uses the rigid-tip approximation to
report Young’s modulus when the sample Poisson ratio is available.

Select **Calculate Batch** to apply the starting settings to the selected
curves. Each row shows a candidate, a result to review, or an explanation of
why the fit failed. Select a row to see the original force trace and the
actual sample segments in bold blue. Gaps indicate unused samples. Adjust the
baseline, force window, or reference and choose **Recalculate Selected Fit**
to update that row. Switch to **Fit relative Z (nm)** to select a fit interval
by dragging on the trace. Use **Export Results CSV** for the summary and **Export
Fitted Curves as SVG** for the marked plots. To return to the review after
reopening a project, select the result sheet and choose **Review Batch Hertz
Fits** from the command palette.

## Electrophysiology (ABF2)

Plotium reads ABF 2.x files with int16 or float32 samples, multiple channels
and sweeps, and embedded DAC/epoch stimuli. ABF1 files and compressed ABF2 data
are not supported; re-export the recording as uncompressed ABF2 from your
acquisition software. The file picker accepts several ABF files at once, and
each file's immediate parent folder becomes its initial, editable cell ID.
For sweeps, filtering, time-window statistics, stimulus handling, and IV
analysis, see [Electrophysiology](/guides/electrophysiology/).

## Tables

CSV, TSV, delimited `.txt`, and XLSX files, as well as tables pasted from the
clipboard, go through the table import preview. Column typing, Origin CSV
headers, and XLSX worksheets are described in
[Import a table](/guides/importing-data/#import-a-table).

## Origin projects (experimental)

Origin `.opj` and `.opju` files can be chosen from both **Open File…** and
**Import Table…**; both routes identify the format from its content, not only
its extension. Worksheets from a supported `.opj` open in the
[table import preview](/guides/importing-data/#import-a-table). Origin does not
need to be installed, launched, or called during import.

Successful import is limited to two exact, content-detected OPJ producer profiles:

- Origin 7.0552 (`CPYA 4.2673 build 552`) imports verified `f64`, `f32`, signed
  `i32`, signed `i16`, fixed-width ASCII text, mixed numeric/text cells, nulls,
  and nonzero row offsets. Project parameters and notes are retained as source
  metadata.
- Origin 9.51 build 195 W64 (`CPYA 4.3268 build 195 W64`) imports worksheet
  names, column names, numeric `f64` values, nulls, and validated empty columns.
  This profile does not yet import text cells, project parameters, or notes.

Compatibility is limited to these profiles as tested; it does not extend to
other files merely because the extension or major Origin version is the same.

Plotium preserves validated Origin window or group names and column names. Each
supported window is represented as one table under the generated worksheet
name `Sheet1`; original worksheet labels are not decoded. Mixed Origin 7
columns are retained as text, and unequal column lengths are padded with nulls.
Long names, units, comments, column designations, dates, categorical values,
and unverified code pages are not guaranteed to import.

An `.opju` file is recognized from its content signature, but `.opju` is not
importable in this release and Plotium creates no partial result.

Unsupported content includes graphs, formulas, scripts, analysis
recomputation, saved analysis results as executable analyses, matrices,
embedded objects, modern OPJ text cells, non-ASCII text without a verified code
page, encrypted or protected projects, unverified OPJ versions or profiles, and
unverified OPJU containers. For the supported Origin 9.51 profile, Plotium stops
after the validated window list and warns that the remaining project objects
were not imported.

Plotium never guesses an import. Corrupt or truncated files, files above the
current 128 MiB input cap, extension/signature mismatches, and malformed or
otherwise unsupported files produce a clear error before any table is
committed. Inside an otherwise supported OPJ, an unsupported worksheet column
may be omitted, or an unsupported non-table object skipped, only when each is
independently framed and its outer boundaries are trusted. Plotium shows a
warning for every such omission, so an imported worksheet may contain only the
supported columns. If framing is ambiguous, Plotium rejects the file rather
than shifting data.

## Zip archives

A `.zip` file is opened as an archived dataset folder.
