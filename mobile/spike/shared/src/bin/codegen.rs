//! Generates the Swift and Kotlin types (Event, Effect, ViewModel, Requests…) with facet.

use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, ValueEnum};
use crux_core::type_generation::facet::{Config, TypeRegistry};
use shared::RecipeApp;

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
    let registry = TypeRegistry::new().register_app::<RecipeApp>()?.build()?;
    match args.language {
        Language::Swift => registry.swift(&Config::builder("App", &args.output_dir).build())?,
        Language::Kotlin => registry.kotlin(
            &Config::builder("com.justingredients.spike", &args.output_dir).build(),
        )?,
    }
    Ok(())
}
