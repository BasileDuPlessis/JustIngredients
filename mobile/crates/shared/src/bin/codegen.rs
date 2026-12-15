//! Generates the Swift and Kotlin types (`Event`, `Effect`, `ViewModel`, `Requests`…) with facet.
//! Run by scripts/generate-bindings.sh; the output is never edited nor committed.

use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, ValueEnum};
use crux_core::type_generation::facet::{Config, TypeRegistry};
use shared::JustIngredients;

#[derive(Copy, Clone, ValueEnum)]
enum Language {
    Swift,
    Kotlin,
}

#[derive(Parser)]
struct Args {
    #[arg(short, long, value_enum)]
    language: Language,
    #[arg(short, long)]
    output_dir: PathBuf,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let registry = TypeRegistry::new()
        .register_app::<JustIngredients>()?
        .build()?;
    match args.language {
        Language::Swift => registry.swift(&Config::builder("App", &args.output_dir).build())?,
        Language::Kotlin => registry
            .kotlin(&Config::builder("com.justingredients.core", &args.output_dir).build())?,
    }
    Ok(())
}
