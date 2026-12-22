//! What the shells draw: one view per screen, the texts already in the phone's language, the
//! measures already in the chosen view and scale. Nothing to decide on the native side.

use facet::Facet;
use serde::{Deserialize, Serialize};

use crate::list;
use crate::model::{Model, Phase, Recipe};
use crate::ops::{Entry, Lang, Units};
use crate::texts::{self, Notice};

#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct ViewModel {
    pub screen: Screen,
    pub sign_in: SignInView,
    pub list: ListView,
    /// The recipes open above the list, the last one on top: the navigation stack.
    pub recipes: Vec<RecipeView>,
    pub settings: SettingsView,
}

#[derive(Facet, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[repr(C)]
pub enum Screen {
    /// Reading the saved session: a blank or launch screen.
    #[default]
    Starting,
    SignIn,
    /// The list, with `recipes` above it.
    Recipes,
}

#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct SignInView {
    /// The browser is open or the code is being traded: the button waits.
    pub busy: bool,
    pub message: Option<String>,
}

#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct ListView {
    pub query: String,
    pub items: Vec<ListItem>,
    /// A refresh or a search is under way.
    pub loading: bool,
    /// "Offline", "The server is busy"…
    pub banner: Option<String>,
    /// Shown instead of the list when `items` is empty.
    pub empty: Option<String>,
}

#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct ListItem {
    pub id: i64,
    pub name: String,
    pub memo: Option<String>,
}

#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)] // independent states of one screen
pub struct RecipeView {
    pub id: i64,
    pub title: String,
    pub memo: Option<String>,
    pub loading: bool,
    /// Asked again while shown (pull to refresh, network back): the gesture's indicator.
    pub refreshing: bool,
    pub banner: Option<String>,
    /// The recipe was deleted: the screen says so, with `banner`, and offers to go back.
    pub gone: bool,
    pub units: Units,
    /// What the scale field holds.
    pub scale_input: String,
    /// "× 4/3 (oeufs : 3 → 4)" when scaled.
    pub scale_line: Option<String>,
    pub scale_error: Option<String>,
    pub ingredients: Vec<IngredientView>,
    pub linked: Vec<ListItem>,
    pub keep_awake: bool,
}

#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct IngredientView {
    pub name: String,
    /// "180 g", "½ c. à c.", "2"; empty without quantity nor unit.
    pub measure: String,
    /// The view converted it from the saved unit (the shells may mark it).
    pub converted: bool,
}

#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[allow(clippy::struct_excessive_bools)] // independent states of one screen
pub struct SettingsView {
    /// The language of measures in use.
    pub lang: Lang,
    /// `lang` is the account's (no choice made on the phone).
    pub lang_from_account: bool,
    /// The unit view of newly opened recipes.
    pub units: Units,
    pub units_from_account: bool,
    pub keep_awake: bool,
    /// "Delete the account?" is asked.
    pub confirming_delete: bool,
    pub deleting: bool,
    pub message: Option<String>,
}

fn item(entry: &Entry) -> ListItem {
    ListItem {
        id: entry.id,
        name: entry.name.clone(),
        memo: entry.memo.clone(),
    }
}

pub(crate) fn view(model: &Model) -> ViewModel {
    let text = |notice: &Notice| notice.text(model.lang);
    ViewModel {
        screen: match model.phase {
            Phase::Starting => Screen::Starting,
            Phase::SignedOut => Screen::SignIn,
            Phase::SignedIn => Screen::Recipes,
        },
        sign_in: SignInView {
            busy: model.auth.signing_in,
            message: model.auth.notice.as_ref().map(text),
        },
        list: list_view(model),
        recipes: model
            .stack
            .iter()
            .map(|recipe| recipe_view(model, recipe))
            .collect(),
        settings: SettingsView {
            lang: model.units_lang(),
            lang_from_account: model.settings.lang.is_none(),
            units: model.default_units(),
            units_from_account: model.settings.units.is_none(),
            keep_awake: model.keep_awake,
            confirming_delete: model.account.confirming_delete,
            deleting: model.account.deleting,
            message: model.account.notice.as_ref().map(text),
        },
    }
}

fn list_view(model: &Model) -> ListView {
    let list = &model.list;
    let query = list.query.trim();
    let items: Vec<ListItem> = match &list.found {
        _ if query.is_empty() => list.entries.iter().map(item).collect(),
        Some((asked, found)) if asked == query => found.iter().map(item).collect(),
        _ => list::matches(&list.entries, query)
            .iter()
            .map(item)
            .collect(),
    };
    let banner = if let Some(notice) = &list.notice {
        Some(notice)
    } else if list.searched_offline {
        Some(&Notice::SearchedOffline)
    } else if list.offline && !list.entries.is_empty() {
        Some(&Notice::Offline)
    } else {
        None
    };
    let empty = if !items.is_empty() || list.loading {
        None
    } else if !query.is_empty() {
        Some(Notice::NothingFound)
    } else if list.offline {
        Some(Notice::OfflineEmpty)
    } else {
        Some(Notice::NoRecipes)
    };
    ListView {
        query: list.query.clone(),
        items,
        loading: list.loading || list.searching.is_some(),
        banner: banner.map(|notice| notice.text(model.lang)),
        empty: empty.map(|notice| notice.text(model.lang)),
    }
}

fn recipe_view(model: &Model, recipe: &Recipe) -> RecipeView {
    let lang = model.units_lang();
    let units = recipe.units.unwrap_or_else(|| model.default_units());
    let factor = recipe.scale.as_ref().map(|scale| scale.ratio.value());
    let data = recipe.data.as_ref();
    let name = data
        .and_then(|data| data.name.clone())
        .or_else(|| recipe.entry.as_ref().map(|entry| entry.name.clone()));
    let banner = if recipe.gone {
        Some(Notice::RecipeGone)
    } else if let Some(notice) = &recipe.notice {
        Some(notice.clone())
    } else if recipe.offline {
        Some(if data.is_some() {
            Notice::Offline
        } else {
            Notice::OfflineEmpty
        })
    } else {
        None
    };
    RecipeView {
        id: recipe.id,
        title: name.unwrap_or_else(|| texts::unnamed(model.lang)),
        memo: data
            .and_then(|data| data.memo.clone())
            .or_else(|| recipe.entry.as_ref().and_then(|entry| entry.memo.clone())),
        loading: recipe.loading && data.is_none(),
        refreshing: recipe.loading && data.is_some(),
        banner: banner.map(|notice| notice.text(model.lang)),
        gone: recipe.gone,
        units,
        scale_input: recipe.scale_input.clone(),
        scale_line: recipe
            .scale
            .as_ref()
            .map(|scale| scale.describe(lang.is_french())),
        scale_error: recipe
            .scale_error
            .as_ref()
            .map(|notice| notice.text(model.lang)),
        ingredients: data
            .into_iter()
            .flat_map(|data| {
                data.ingredients.iter().map(move |ingredient| {
                    let shown = domain::unit_view::show_card_measure(
                        ingredient.quantity,
                        ingredient.unit.as_deref(),
                        &ingredient.name,
                        units.view(),
                        lang.is_french(),
                        data.english_recipe,
                        factor,
                    );
                    IngredientView {
                        name: ingredient.name.clone(),
                        measure: shown.text,
                        converted: shown.converted,
                    }
                })
            })
            .collect(),
        linked: data
            .into_iter()
            .flat_map(|data| data.linked.iter().map(item))
            .collect(),
        keep_awake: model.keep_awake,
    }
}
