//! Command line tool of the terrain model.
//!
//! - `pp-terrain <folder>`: reads `layers.json` and `legs.json` from the folder and prints their counts.
//! - `pp-terrain bench <folder> [runs]`: builds the terrain model from `layers.json` several times (5 by
//!   default) and prints the time of each build and the median, to compare with `timings.json` of the C#
//!   reference.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use pp_terrain::layers::ExtractedLayers;
use pp_terrain::legs::EventLegs;
use pp_terrain::model::TerrainModel;

/// Index contour interval of the reference run (every 5th contour).
const INDEX_EVERY: i32 = 5;

/// Runs the subcommand given on the command line.
fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [command, folder, rest @ ..] if command == "bench" => {
            let runs = rest.first().and_then(|text| text.parse::<usize>().ok()).unwrap_or(5).max(1);
            bench(&PathBuf::from(folder), runs)
        }
        [folder] => counts(&PathBuf::from(folder)),
        _ => {
            eprintln!("usage: pp-terrain <folder> | pp-terrain bench <folder> [runs]");
            ExitCode::from(1)
        }
    }
}

/// Reads the layers of a folder, printing the error if they cannot be read.
fn read_layers(folder: &Path) -> Option<ExtractedLayers> {
    match ExtractedLayers::load(&folder.join("layers.json")) {
        Ok(layers) => Some(layers),
        Err(error) => {
            eprintln!("layers.json: {error}");
            None
        }
    }
}

/// Prints the counts of the layers and of the legs of a folder.
fn counts(folder: &Path) -> ExitCode {
    let Some(layers) = read_layers(folder) else { return ExitCode::from(2) };
    let legs = match EventLegs::load(&folder.join("legs.json")) {
        Ok(legs) => legs,
        Err(error) => {
            eprintln!("legs.json: {error}");
            return ExitCode::from(2);
        }
    };
    println!(
        "contours {} ticks {} anchors {} inventory lines {} inventory points {} excluded {}",
        layers.contours.len(),
        layers.ticks.len(),
        layers.anchors.len(),
        layers.inventory_lines.len(),
        layers.inventory_points.len(),
        layers.excluded.len()
    );
    let leg_count: usize = legs.courses.iter().map(|course| course.legs.len()).sum();
    println!("courses {} legs {}", legs.courses.len(), leg_count);
    ExitCode::SUCCESS
}

/// Builds the model `runs` times and prints the time of each build, the median and the size of the result.
fn bench(folder: &Path, runs: usize) -> ExitCode {
    let start = Instant::now();
    let Some(layers) = read_layers(folder) else { return ExitCode::from(2) };
    println!("read layers.json: {:.3} s", start.elapsed().as_secs_f64());

    let mut seconds = Vec::with_capacity(runs);
    for run in 1..=runs {
        let start = Instant::now();
        let model = TerrainModel::build(layers.clone(), INDEX_EVERY);
        let elapsed = start.elapsed().as_secs_f64();
        let triangles = model.surface().map_or(0, |surface| surface.tin.triangles().len());
        println!(
            "build {run}: {elapsed:.3} s ({} levelled contours, {triangles} triangles)",
            model.levelled_contours()
        );
        seconds.push(elapsed);
    }
    seconds.sort_by(f64::total_cmp);
    println!("median: {:.3} s", seconds[seconds.len() / 2]);
    ExitCode::SUCCESS
}
