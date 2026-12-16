//! The checks of typed input, in the `domain` crate (shared with the mobile app). The functions
//! that refuse an input give an [`AppError`] here, as the bot and the doors expect.

use crate::errors::AppError;
use crate::text_processing::MeasurementMatch;

pub use domain::validation::{
    MAX_INGREDIENT_NAME_CHARS, MAX_NOTE_CHARS, MAX_QUANTITY, MAX_RECIPE_NAME_CHARS, clean_note,
    format_quantity, parse_quantity, parse_quantity_answer, parse_quantity_with_unit,
};

/// A recipe name, trimmed; see [`domain::validation::validate_recipe_name`].
pub fn validate_recipe_name(name: &str) -> Result<&str, AppError> {
    Ok(domain::validation::validate_recipe_name(name)?)
}

/// A recipe note, cleaned; see [`domain::validation::validate_recipe_note`].
pub fn validate_recipe_note(input: &str) -> Result<String, AppError> {
    Ok(domain::validation::validate_recipe_note(input)?)
}

/// See [`domain::validation::validate_basic_input`].
pub fn validate_basic_input(input: &str) -> Result<(), AppError> {
    Ok(domain::validation::validate_basic_input(input)?)
}

/// See [`domain::validation::validate_quantity_range`].
pub fn validate_quantity_range(measurement_match: &MeasurementMatch) -> Result<(), AppError> {
    Ok(domain::validation::validate_quantity_range(
        measurement_match,
    )?)
}

/// A typed ingredient line; see [`domain::validation::parse_ingredient_from_text`].
pub fn parse_ingredient_from_text(input: &str) -> Result<MeasurementMatch, AppError> {
    Ok(domain::validation::parse_ingredient_from_text(input)?)
}
