//! The texts the core shows, in the phone's language (French or English): states and errors,
//! never a raw Rust error (plan §7). The fixed labels of the screens (titles, buttons) are the
//! shells' (M9).

use domain::scaling::ScaleError;

use crate::ops::Lang;

/// A state or an error the person is told about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    /// The app was built with a wrong server address.
    BadConfig,
    /// No network: what is shown comes from the phone.
    Offline,
    /// No network, for an action that needs it.
    NoNetwork,
    /// No network and nothing saved on the phone yet.
    OfflineEmpty,
    SessionExpired,
    SignInDenied,
    SignInFailed,
    /// 429, 503, 504: try again later.
    Busy,
    /// Any other refusal or unreadable answer.
    Failed,
    AccountDeleted,
    /// The token cannot delete the account (an app signed in before M4).
    DeleteRefused,
    /// The recipe was deleted (in the bot, or by an assistant).
    RecipeGone,
    /// No recipe yet.
    NoRecipes,
    /// A search found nothing.
    NothingFound,
    /// The search ran on the phone: the server could not be reached.
    SearchedOffline,
    Scale(ScaleError),
}

impl Notice {
    #[must_use]
    pub fn text(&self, lang: Lang) -> String {
        let french = lang.is_french();
        let pick = |fr: &str, en: &str| if french { fr } else { en }.to_string();
        match self {
            Self::BadConfig => pick(
                "Cette version de l’app est mal configurée.",
                "This build of the app is misconfigured.",
            ),
            Self::Offline => pick(
                "Hors ligne : recettes enregistrées sur le téléphone.",
                "Offline: recipes saved on this phone.",
            ),
            Self::NoNetwork => pick(
                "Pas de réseau. Réessayez une fois connecté.",
                "No network. Please try again once online.",
            ),
            Self::OfflineEmpty => pick(
                "Hors ligne, et rien n’est encore enregistré sur le téléphone.",
                "Offline, and nothing is saved on this phone yet.",
            ),
            Self::SessionExpired => pick(
                "Votre connexion a expiré : reconnectez-vous.",
                "Your session has expired: please sign in again.",
            ),
            Self::SignInDenied => pick("Connexion refusée.", "Sign-in declined."),
            Self::SignInFailed => pick(
                "La connexion n’a pas abouti. Réessayez.",
                "Sign-in did not complete. Please try again.",
            ),
            Self::Busy => pick(
                "Le serveur est occupé. Réessayez dans un instant.",
                "The server is busy. Please try again shortly.",
            ),
            Self::Failed => pick(
                "Une erreur est survenue. Réessayez.",
                "Something went wrong. Please try again.",
            ),
            Self::AccountDeleted => pick(
                "Votre compte et vos recettes sont supprimés.",
                "Your account and your recipes are deleted.",
            ),
            Self::DeleteRefused => pick(
                "Reconnectez-vous pour supprimer le compte.",
                "Sign in again to delete the account.",
            ),
            Self::RecipeGone => pick(
                "Cette recette a été supprimée.",
                "This recipe has been deleted.",
            ),
            Self::NoRecipes => pick(
                "Aucune recette. Envoyez une photo de recette au bot Telegram.",
                "No recipes yet. Send a recipe photo to the Telegram bot.",
            ),
            Self::NothingFound => pick("Aucune recette trouvée.", "No recipe found."),
            Self::SearchedOffline => pick(
                "Hors ligne : recherche dans les recettes du téléphone.",
                "Offline: searching the recipes on this phone.",
            ),
            Self::Scale(error) => scale_error(error, french),
        }
    }
}

fn scale_error(error: &ScaleError, french: bool) -> String {
    match (error, french) {
        (ScaleError::NotUnderstood, true) => {
            "Je n’ai pas compris. Essayez « x2 », « 4 oeufs » ou « 4 à 6 personnes ».".into()
        }
        (ScaleError::NotUnderstood, false) => {
            "Not understood. Try “x2”, “4 eggs” or “4 to 6 servings”.".into()
        }
        (ScaleError::OutOfRange, true) => "Entre un dixième et dix fois la recette.".into(),
        (ScaleError::OutOfRange, false) => "Between a tenth and ten times the recipe.".into(),
        (ScaleError::NoSuchIngredient(name), true) => format!("Pas de « {name} » dans la recette."),
        (ScaleError::NoSuchIngredient(name), false) => format!("No “{name}” in the recipe."),
        (ScaleError::Ambiguous(names), true) => format!("Lequel : {} ?", names.join(", ")),
        (ScaleError::Ambiguous(names), false) => format!("Which one: {}?", names.join(", ")),
        (ScaleError::Repeated(name), true) => {
            format!("« {name} » apparaît plusieurs fois : donnez plutôt un facteur (x2).")
        }
        (ScaleError::Repeated(name), false) => {
            format!("“{name}” appears more than once: give a factor instead (x2).")
        }
        (ScaleError::NoQuantity(name), true) => format!("« {name} » n’a pas de quantité."),
        (ScaleError::NoQuantity(name), false) => format!("“{name}” has no quantity."),
        (ScaleError::OtherUnit(name), true) => {
            format!("« {name} » est mesuré dans une autre unité.")
        }
        (ScaleError::OtherUnit(name), false) => format!("“{name}” is measured in another unit."),
    }
}

/// The title of a recipe saved without a name.
#[must_use]
pub fn unnamed(lang: Lang) -> String {
    if lang.is_french() {
        "Recette sans nom"
    } else {
        "Untitled recipe"
    }
    .to_string()
}
