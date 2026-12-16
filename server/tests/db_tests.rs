use anyhow::Result;
use just_ingredients::db::*;
use sqlx::PgPool;

/// Database tests run against a fresh database created by `#[sqlx::test]` for each test,
/// so they can run in parallel and never touch the database `DATABASE_URL` points to.
/// They are ignored by default (no Postgres needed for `cargo test`); CI runs them with
/// `cargo test --test db_tests -- --include-ignored`.

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn test_user_operations(pool: PgPool) -> Result<()> {
    init_database_schema(&pool).await?;
    test_user_operations_impl(&pool).await
}

async fn test_user_operations_impl(pool: &PgPool) -> Result<()> {
    let user = get_or_create_user(pool, 12345, Some("fr")).await?;
    assert_eq!(user.telegram_id, 12345);
    assert_eq!(user.language_code, "fr");

    // Test getting existing user
    let user2 = get_or_create_user(pool, 12345, Some("en")).await?;
    assert_eq!(user2.id, user.id); // Should return same user
    assert_eq!(user2.language_code, "fr"); // Should keep original language

    // Test get_user_by_telegram_id
    let found_user = get_user_by_telegram_id(pool, 12345).await?;
    assert_eq!(found_user, Some(user));

    Ok(())
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn test_recipe_operations(pool: PgPool) -> Result<()> {
    init_database_schema(&pool).await?;
    test_recipe_operations_impl(&pool).await
}

/// A recipe of `telegram_id`, whose user row is created first (the foreign key of migration 9).
async fn recipe_of(pool: &PgPool, telegram_id: i64, content: &str) -> Result<i64> {
    get_or_create_user(pool, telegram_id, Some("en")).await?;
    create_recipe(pool, telegram_id, content).await
}

async fn test_recipe_operations_impl(pool: &PgPool) -> Result<()> {
    let recipe_id = recipe_of(pool, 12345, "Test OCR content").await?;
    assert!(recipe_id > 0);

    let recipe = read_recipe_with_name(pool, 12345, recipe_id)
        .await?
        .expect("the recipe just created");
    assert_eq!(recipe.telegram_id, 12345);
    assert_eq!(recipe.content, "Test OCR content");

    assert!(delete_recipe(pool, 12345, recipe_id).await?);
    assert!(
        read_recipe_with_name(pool, 12345, recipe_id)
            .await?
            .is_none()
    );

    Ok(())
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn test_ingredient_operations(pool: PgPool) -> Result<()> {
    init_database_schema(&pool).await?;
    test_ingredient_operations_impl(&pool).await
}

async fn test_ingredient_operations_impl(pool: &PgPool) -> Result<()> {
    let (recipe_id, ingredient_id) = create_recipe_with_ingredient(pool, 12345, "Cake").await?;

    let ingredients = get_recipe_ingredients(pool, 12345, recipe_id).await?;
    assert_eq!(ingredients.len(), 1);
    assert_eq!(ingredients[0].id, ingredient_id);
    assert_eq!(ingredients[0].recipe_id, Some(recipe_id));
    assert_eq!(ingredients[0].name, "flour");
    assert_eq!(ingredients[0].quantity, Some(2.0));
    assert_eq!(ingredients[0].unit.as_deref(), Some("cups"));

    // The edit of a saved recipe: one update, then one deletion
    let bread_flour = NewIngredient {
        name: "bread flour",
        quantity: Some(3.0),
        unit: Some("cups"),
    };
    apply_ingredient_changes(
        pool,
        12345,
        recipe_id,
        Some("en"),
        &[IngredientUpdate {
            id: ingredient_id,
            ingredient: bread_flour,
        }],
        &[],
        &[],
    )
    .await?;
    let ingredients = get_recipe_ingredients(pool, 12345, recipe_id).await?;
    assert_eq!(ingredients[0].name, "bread flour");
    assert_eq!(ingredients[0].quantity, Some(3.0));

    apply_ingredient_changes(
        pool,
        12345,
        recipe_id,
        Some("en"),
        &[],
        &[],
        &[ingredient_id],
    )
    .await?;
    assert!(
        get_recipe_ingredients(pool, 12345, recipe_id)
            .await?
            .is_empty()
    );

    Ok(())
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn test_save_recipe_is_all_or_nothing(pool: PgPool) -> Result<()> {
    init_database_schema(&pool).await?;
    let ingredients = [
        NewIngredient {
            name: "farine",
            quantity: Some(200.0),
            unit: Some("g"),
        },
        NewIngredient {
            name: "sel",
            quantity: None,
            unit: None,
        },
    ];
    let saved = save_recipe(
        &pool,
        12345,
        Some("fr"),
        "200 g farine\nsel",
        "Pain",
        &ingredients,
    )
    .await?;
    let recipe = read_recipe_with_name(&pool, 12345, saved.recipe_id)
        .await?
        .expect("saved");
    assert_eq!(recipe.recipe_name.as_deref(), Some("Pain"));
    let stored = get_recipe_ingredients(&pool, 12345, saved.recipe_id).await?;
    assert_eq!(stored.len(), 2);
    assert_eq!(
        stored
            .iter()
            .find(|i| i.name == "sel")
            .and_then(|i| i.quantity),
        None
    );

    // The same user is reused, never duplicated
    let again = save_recipe(&pool, 12345, Some("en"), "x", "Tarte", &ingredients).await?;
    assert_eq!(again.user_id, saved.user_id);

    // An ingredient that cannot be stored (name over 255 characters) leaves nothing behind
    let too_long = "x".repeat(300);
    let failing = [
        NewIngredient {
            name: "beurre",
            quantity: Some(50.0),
            unit: Some("g"),
        },
        NewIngredient {
            name: &too_long,
            quantity: None,
            unit: None,
        },
    ];
    assert!(
        save_recipe(&pool, 12345, Some("fr"), "x", "Ratée", &failing)
            .await
            .is_err()
    );
    let (recipes, total) = get_user_recipes_alphabetical(&pool, 12345, 10, 0).await?;
    assert_eq!(total, 2, "the failed save added no recipe: {recipes:?}");
    assert!(recipes.iter().all(|r| r.name != "Ratée"));
    Ok(())
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn test_apply_ingredient_changes_writes_exact_values_in_one_go(pool: PgPool) -> Result<()> {
    init_database_schema(&pool).await?;
    let saved = save_recipe(
        &pool,
        555,
        Some("fr"),
        "x",
        "Gâteau",
        &[
            NewIngredient {
                name: "sucre",
                quantity: Some(1.0),
                unit: Some("cup"),
            },
            NewIngredient {
                name: "sel",
                quantity: Some(2.0),
                unit: Some("g"),
            },
            NewIngredient {
                name: "beurre",
                quantity: Some(50.0),
                unit: Some("g"),
            },
        ],
    )
    .await?;
    let before = get_recipe_ingredients(&pool, 555, saved.recipe_id).await?;
    let id = |name: &str| {
        before
            .iter()
            .find(|i| i.name == name)
            .map(|i| i.id)
            .expect(name)
    };

    // Another user's recipe: refused, nothing written
    let refused =
        apply_ingredient_changes(&pool, 999, saved.recipe_id, None, &[], &[], &[id("beurre")])
            .await;
    assert!(refused.is_err());
    assert_eq!(
        get_recipe_ingredients(&pool, 555, saved.recipe_id)
            .await?
            .len(),
        3
    );

    apply_ingredient_changes(
        &pool,
        555,
        saved.recipe_id,
        Some("fr"),
        &[
            IngredientUpdate {
                id: id("sucre"),
                ingredient: NewIngredient {
                    name: "sucre",
                    quantity: Some(0.5),
                    unit: Some("cup"),
                },
            },
            IngredientUpdate {
                id: id("sel"),
                ingredient: NewIngredient {
                    name: "sel",
                    quantity: None,
                    unit: None,
                },
            },
        ],
        &[NewIngredient {
            name: "lait",
            quantity: Some(200.0),
            unit: Some("ml"),
        }],
        &[id("beurre")],
    )
    .await?;
    let after = get_recipe_ingredients(&pool, 555, saved.recipe_id).await?;
    let find = |name: &str| after.iter().find(|i| i.name == name);
    assert_eq!(find("sucre").and_then(|i| i.quantity), Some(0.5));
    let salt = find("sel").expect("sel");
    assert_eq!(
        (salt.quantity, salt.unit.as_deref()),
        (None, None),
        "quantity and unit cleared"
    );
    assert!(find("lait").is_some());
    assert!(find("beurre").is_none());
    Ok(())
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn test_delete_recipe_removes_its_ingredients(pool: PgPool) -> Result<()> {
    init_database_schema(&pool).await?;
    let ingredients = [NewIngredient {
        name: "farine",
        quantity: Some(1.0),
        unit: None,
    }];
    let saved = save_recipe(&pool, 777, None, "x", "Crêpes", &ingredients).await?;
    assert!(
        !delete_recipe(&pool, 999, saved.recipe_id).await?,
        "another user's recipe"
    );
    assert!(delete_recipe(&pool, 777, saved.recipe_id).await?);
    assert!(
        read_recipe_with_name(&pool, 777, saved.recipe_id)
            .await?
            .is_none()
    );
    assert!(
        get_recipe_ingredients(&pool, 777, saved.recipe_id)
            .await?
            .is_empty()
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn test_get_user_recipes_alphabetical(pool: PgPool) -> Result<()> {
    init_database_schema(&pool).await?;

    // Two recipes with the same name stay two entries (older versions did not number them);
    // the unnamed one is left out
    let mut ids = Vec::new();
    for name in ["Tarte", "Crêpes", "Tarte"] {
        let id = recipe_of(&pool, 12345, "content").await?;
        update_recipe_name(&pool, 12345, id, name).await?;
        ids.push(id);
    }
    recipe_of(&pool, 12345, "unnamed").await?;
    let other = recipe_of(&pool, 67890, "content").await?;
    update_recipe_name(&pool, 67890, other, "Pancakes").await?;

    let (recipes, total) = get_user_recipes_alphabetical(&pool, 12345, 2, 0).await?;
    assert_eq!(total, 3);
    let page: Vec<(i64, &str)> = recipes.iter().map(|r| (r.id, r.name.as_str())).collect();
    assert_eq!(
        page,
        vec![(ids[1], "Crêpes"), (ids[0], "Tarte")],
        "alphabetical, then the oldest of same names"
    );

    let (recipes, total) = get_user_recipes_alphabetical(&pool, 12345, 2, 2).await?;
    assert_eq!(total, 3);
    assert_eq!(recipes.len(), 1);
    assert_eq!(recipes[0].id, ids[2]);

    let (recipes, total) = get_user_recipes_alphabetical(&pool, 99999, 3, 0).await?;
    assert_eq!((recipes.len(), total), (0, 0));

    assert!(
        get_user_recipes_alphabetical(&pool, 12345, 0, 0)
            .await
            .is_err()
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn test_has_duplicate_recipes(pool: PgPool) -> Result<()> {
    init_database_schema(&pool).await?;
    test_has_duplicate_recipes_impl(&pool).await
}

async fn test_has_duplicate_recipes_impl(pool: &PgPool) -> Result<()> {
    // Create multiple recipes with the same name
    let recipe1_id = recipe_of(pool, 12345, "flour 2 cups").await?;
    update_recipe_name(pool, 12345, recipe1_id, "Chocolate Cake").await?;

    let recipe2_id = recipe_of(pool, 12345, "butter 100g").await?;
    update_recipe_name(pool, 12345, recipe2_id, "Chocolate Cake").await?;

    // Create single recipe with different name
    let recipe3_id = recipe_of(pool, 12345, "milk 250ml").await?;
    update_recipe_name(pool, 12345, recipe3_id, "Vanilla Pudding").await?;

    // Test duplicate detection - should return true for "Chocolate Cake"
    let has_duplicates = has_duplicate_recipes(pool, 12345, "Chocolate Cake").await?;
    assert!(has_duplicates);

    // Test no duplicates - should return false for "Vanilla Pudding"
    let has_duplicates = has_duplicate_recipes(pool, 12345, "Vanilla Pudding").await?;
    assert!(!has_duplicates);

    // Test non-existent recipe name - should return false
    let has_duplicates = has_duplicate_recipes(pool, 12345, "Non-existent Recipe").await?;
    assert!(!has_duplicates);

    // Test with different user - should return false even if name exists for another user
    let has_duplicates = has_duplicate_recipes(pool, 67890, "Chocolate Cake").await?;
    assert!(!has_duplicates);

    Ok(())
}

// Ownership (IMP-002): recipe ids come from client-controlled callback data, so every
// recipe and ingredient query must be scoped by the owner. User B must get "not found"
// for user A's data, and user A must still be able to use it.
//
// Telegram ids are far from the sequential recipe/ingredient ids so that swapping the
// owner and id arguments cannot accidentally pass.
const OWNER_A: i64 = 111_111_111;
const OTHER_B: i64 = 222_222_222;

/// Create a named recipe with one ingredient for `telegram_id`.
/// Returns (recipe_id, ingredient_id).
async fn create_recipe_with_ingredient(
    pool: &PgPool,
    telegram_id: i64,
    recipe_name: &str,
) -> Result<(i64, i64)> {
    let user = get_or_create_user(pool, telegram_id, Some("en")).await?;
    let recipe_id = create_recipe(pool, telegram_id, "flour 2 cups").await?;
    assert!(update_recipe_name(pool, telegram_id, recipe_id, recipe_name).await?);
    let ingredient_id = create_ingredient(
        pool,
        user.id,
        Some(recipe_id),
        "flour",
        Some(2.0),
        Some("cups"),
        "flour 2 cups",
    )
    .await?;
    Ok((recipe_id, ingredient_id))
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn test_recipe_reads_are_scoped_by_owner(pool: PgPool) -> Result<()> {
    init_database_schema(&pool).await?;
    test_recipe_reads_are_scoped_by_owner_impl(&pool).await
}

async fn test_recipe_reads_are_scoped_by_owner_impl(pool: &PgPool) -> Result<()> {
    let (recipe_id, _) = create_recipe_with_ingredient(pool, OWNER_A, "Secret Cake").await?;
    // B exists too, so "not found" is not just a missing user
    create_recipe_with_ingredient(pool, OTHER_B, "Other Cake").await?;

    // User B: A's recipe is not found
    assert!(
        read_recipe_with_name(pool, OTHER_B, recipe_id)
            .await?
            .is_none()
    );
    assert!(
        get_recipe_ingredients(pool, OTHER_B, recipe_id)
            .await?
            .is_empty()
    );

    // User A: still sees the recipe and its ingredients
    let recipe = read_recipe_with_name(pool, OWNER_A, recipe_id)
        .await?
        .expect("owner should read own recipe with name");
    assert_eq!(recipe.recipe_name.as_deref(), Some("Secret Cake"));
    assert_eq!(
        get_recipe_ingredients(pool, OWNER_A, recipe_id)
            .await?
            .len(),
        1
    );

    Ok(())
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn test_recipe_writes_are_scoped_by_owner(pool: PgPool) -> Result<()> {
    init_database_schema(&pool).await?;
    test_recipe_writes_are_scoped_by_owner_impl(&pool).await
}

async fn test_recipe_writes_are_scoped_by_owner_impl(pool: &PgPool) -> Result<()> {
    let (recipe_id, _) = create_recipe_with_ingredient(pool, OWNER_A, "Secret Cake").await?;
    get_or_create_user(pool, OTHER_B, Some("en")).await?;

    // User B: the rename and the delete the bot does report "not found" and change nothing
    assert_eq!(
        rename_recipe(pool, OTHER_B, recipe_id, "Stolen").await?,
        None
    );
    assert!(!delete_recipe(pool, OTHER_B, recipe_id).await?);

    let recipe = read_recipe_with_name(pool, OWNER_A, recipe_id)
        .await?
        .expect("B must not delete A's recipe");
    assert_eq!(recipe.recipe_name.as_deref(), Some("Secret Cake"));
    assert_eq!(
        get_recipe_ingredients(pool, OWNER_A, recipe_id)
            .await?
            .len(),
        1,
        "B's delete attempt must not remove A's ingredients"
    );

    // User A: can rename and delete
    assert_eq!(
        rename_recipe(pool, OWNER_A, recipe_id, "Renamed Cake").await?,
        Some("Renamed Cake".to_string())
    );
    let recipe = read_recipe_with_name(pool, OWNER_A, recipe_id)
        .await?
        .expect("owner should read own recipe");
    assert_eq!(recipe.recipe_name.as_deref(), Some("Renamed Cake"));

    assert!(delete_recipe(pool, OWNER_A, recipe_id).await?);
    assert!(
        read_recipe_with_name(pool, OWNER_A, recipe_id)
            .await?
            .is_none()
    );
    assert!(
        get_recipe_ingredients(pool, OWNER_A, recipe_id)
            .await?
            .is_empty()
    );

    Ok(())
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn test_ingredient_operations_are_scoped_by_owner(pool: PgPool) -> Result<()> {
    init_database_schema(&pool).await?;
    test_ingredient_operations_are_scoped_by_owner_impl(&pool).await
}

async fn test_ingredient_operations_are_scoped_by_owner_impl(pool: &PgPool) -> Result<()> {
    let (recipe_id, ingredient_id) =
        create_recipe_with_ingredient(pool, OWNER_A, "Secret Cake").await?;
    get_or_create_user(pool, OTHER_B, Some("en")).await?;
    let salt = || NewIngredient {
        name: "salt",
        quantity: Some(9.0),
        unit: Some("kg"),
    };

    // User B: the edit the bot does (update, addition, deletion) is refused as a whole
    let stolen = apply_ingredient_changes(
        pool,
        OTHER_B,
        recipe_id,
        Some("en"),
        &[IngredientUpdate {
            id: ingredient_id,
            ingredient: salt(),
        }],
        &[salt()],
        &[ingredient_id],
    )
    .await;
    assert!(stolen.is_err(), "B cannot edit A's recipe");
    let ingredients = get_recipe_ingredients(pool, OWNER_A, recipe_id).await?;
    assert_eq!(ingredients.len(), 1, "nothing added nor deleted");
    assert_eq!(ingredients[0].name, "flour");
    assert_eq!(ingredients[0].quantity, Some(2.0));

    // User A: can edit
    apply_ingredient_changes(
        pool,
        OWNER_A,
        recipe_id,
        Some("en"),
        &[IngredientUpdate {
            id: ingredient_id,
            ingredient: NewIngredient {
                name: "bread flour",
                quantity: Some(3.0),
                unit: None,
            },
        }],
        &[],
        &[],
    )
    .await?;
    let ingredients = get_recipe_ingredients(pool, OWNER_A, recipe_id).await?;
    assert_eq!(ingredients[0].name, "bread flour");
    assert_eq!(ingredients[0].quantity, Some(3.0));

    Ok(())
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn test_schema_validation(pool: PgPool) -> Result<()> {
    init_database_schema(&pool).await?;
    test_schema_validation_impl(&pool).await
}

async fn test_schema_validation_impl(pool: &PgPool) -> Result<()> {
    // Schema should be valid after initialization
    validate_database_schema(pool).await?;

    // Test that validation fails if a required table is missing
    sqlx::query("DROP TABLE IF EXISTS ingredients CASCADE")
        .execute(pool)
        .await?;

    let result = validate_database_schema(pool).await;
    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("ingredients"));

    // Recreate the table and test again. The migration is recorded as applied, so reset the
    // migration state first, otherwise init_database_schema has nothing to apply (the scripts
    // are idempotent: they run again over what is left).
    sqlx::query("DROP TABLE IF EXISTS _sqlx_migrations CASCADE")
        .execute(pool)
        .await?;
    init_database_schema(pool).await?;
    validate_database_schema(pool).await?;

    Ok(())
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn test_migration_system(pool: PgPool) -> Result<()> {
    init_database_schema(&pool).await?;
    test_migration_system_impl(&pool).await
}

async fn test_migration_system_impl(pool: &PgPool) -> Result<()> {
    // Every migration applied and recorded by sqlx
    assert_eq!(migrations::current_version(pool).await?, 18);
    validate_database_schema(pool).await?;

    // Reverted with the down scripts, one version at a time, then all
    migrations::undo_to(pool, 17).await?;
    assert_eq!(migrations::current_version(pool).await?, 17);
    assert!(
        validate_database_schema(pool).await.is_err(),
        "recipes.updated_at is required"
    );
    migrations::undo_to(pool, 16).await?;
    assert_eq!(migrations::current_version(pool).await?, 16);
    assert!(
        validate_database_schema(pool).await.is_err(),
        "chat_messages.scale is required"
    );
    migrations::undo_to(pool, 15).await?;
    assert_eq!(migrations::current_version(pool).await?, 15);
    assert!(
        validate_database_schema(pool).await.is_err(),
        "photo_imports is required"
    );
    migrations::undo_to(pool, 14).await?;
    assert_eq!(migrations::current_version(pool).await?, 14);
    assert!(
        validate_database_schema(pool).await.is_err(),
        "user_photo_days is required"
    );
    migrations::undo_to(pool, 13).await?;
    assert_eq!(migrations::current_version(pool).await?, 13);
    assert!(
        validate_database_schema(pool).await.is_err(),
        "oauth_requests.claimed_at is required"
    );
    migrations::undo_to(pool, 12).await?;
    assert_eq!(migrations::current_version(pool).await?, 12);
    assert!(
        validate_database_schema(pool).await.is_err(),
        "oauth_grants is required"
    );
    migrations::undo_to(pool, 11).await?;
    assert_eq!(migrations::current_version(pool).await?, 11);
    assert!(
        validate_database_schema(pool).await.is_err(),
        "events is required"
    );
    migrations::undo_to(pool, 10).await?;
    assert_eq!(migrations::current_version(pool).await?, 10);
    assert!(
        validate_database_schema(pool).await.is_err(),
        "api_tokens is required"
    );
    migrations::undo_to(pool, 9).await?;
    assert_eq!(migrations::current_version(pool).await?, 9);
    assert!(
        validate_database_schema(pool).await.is_err(),
        "recipes.note is required"
    );
    migrations::undo_to(pool, 7).await?;
    assert_eq!(migrations::current_version(pool).await?, 7);
    assert!(
        validate_database_schema(pool).await.is_err(),
        "dialogues is required"
    );
    migrations::undo_to(pool, 6).await?;
    assert_eq!(migrations::current_version(pool).await?, 6);
    assert!(
        validate_database_schema(pool).await.is_err(),
        "usage_days is required"
    );
    migrations::undo_to(pool, 5).await?;
    assert_eq!(migrations::current_version(pool).await?, 5);
    assert!(
        validate_database_schema(pool).await.is_err(),
        "recipe_links is required"
    );
    migrations::undo_to(pool, 4).await?;
    assert_eq!(migrations::current_version(pool).await?, 4);
    assert!(
        validate_database_schema(pool).await.is_err(),
        "users.unit_view is required"
    );
    migrations::undo_to(pool, 0).await?;
    assert_eq!(migrations::current_version(pool).await?, 0);
    assert!(validate_database_schema(pool).await.is_err());

    // And applied again from nothing
    init_database_schema(pool).await?;
    assert_eq!(migrations::current_version(pool).await?, 18);
    validate_database_schema(pool).await?;

    Ok(())
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn test_schema_validation_details(pool: PgPool) -> Result<()> {
    init_database_schema(&pool).await?;
    test_schema_validation_details_impl(&pool).await
}

async fn test_schema_validation_details_impl(pool: &PgPool) -> Result<()> {
    // Test that all expected columns exist with correct types

    // Check users table columns
    let user_columns = vec![
        ("id", "bigint"),
        ("telegram_id", "bigint"),
        ("language_code", "character varying"),
        ("created_at", "timestamp with time zone"),
        ("updated_at", "timestamp with time zone"),
    ];

    for (col_name, _expected_type) in user_columns {
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM information_schema.columns
             WHERE table_name = 'users' AND column_name = $1 AND table_schema = 'public')",
        )
        .bind(col_name)
        .fetch_one(pool)
        .await?;
        assert!(exists, "Column {} should exist in users table", col_name);
    }

    // Check ingredients table has raw_text column
    let has_raw_text: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM information_schema.columns
         WHERE table_name = 'ingredients' AND column_name = 'raw_text' AND table_schema = 'public')"
    )
    .fetch_one(pool)
    .await?;
    assert!(
        has_raw_text,
        "raw_text column should exist in ingredients table"
    );

    // Check that required indexes exist
    let indexes = vec![
        ("recipes_content_tsv_idx", "recipes"),
        ("ingredients_user_id_idx", "ingredients"),
        ("ingredients_recipe_id_idx", "ingredients"),
    ];

    for (index_name, table_name) in indexes {
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM pg_indexes WHERE tablename = $1 AND indexname = $2)",
        )
        .bind(table_name)
        .bind(index_name)
        .fetch_one(pool)
        .await?;
        assert!(
            exists,
            "Index {} should exist on table {}",
            index_name, table_name
        );
    }

    Ok(())
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn deleting_a_recipe_alone_deletes_its_ingredients(pool: PgPool) -> Result<()> {
    init_database_schema(&pool).await?;
    let new = |name| NewIngredient {
        name,
        quantity: Some(2.0),
        unit: Some("g"),
    };
    let saved = save_recipe(
        &pool,
        4242,
        Some("fr"),
        "200 g farine\n2 g sel",
        "Pain",
        &[new("farine"), new("sel")],
    )
    .await?;

    let raw_texts: Vec<Option<String>> =
        sqlx::query_scalar("SELECT raw_text FROM ingredients WHERE recipe_id = $1")
            .bind(saved.recipe_id)
            .fetch_all(&pool)
            .await?;
    assert_eq!(
        raw_texts,
        vec![None, None],
        "the text is kept once, on the recipe"
    );

    sqlx::query("DELETE FROM recipes WHERE id = $1")
        .bind(saved.recipe_id)
        .execute(&pool)
        .await?;
    let left: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM ingredients WHERE recipe_id = $1")
        .bind(saved.recipe_id)
        .fetch_one(&pool)
        .await?;
    assert_eq!(left, 0);

    // The table is tiny, so forbid sequential scans to see whether the index serves the query
    let mut conn = pool.acquire().await?;
    sqlx::query("SET enable_seqscan = off")
        .execute(&mut *conn)
        .await?;
    let plan: Vec<String> = sqlx::query_scalar(
        "EXPLAIN SELECT id FROM recipes WHERE telegram_id = 4242 ORDER BY created_at DESC, id DESC",
    )
    .fetch_all(&mut *conn)
    .await?;
    assert!(
        plan.iter()
            .any(|line| line.contains("recipes_telegram_id_created_at_idx")),
        "{plan:?}"
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn edited_ingredients_keep_their_place(pool: PgPool) -> Result<()> {
    init_database_schema(&pool).await?;
    // Saved in one transaction: every ingredient gets the same created_at, so only the id
    // tiebreaker of get_recipe_ingredients fixes their order. Without it the order depends on
    // the table layout; this test could not make it fail locally, it guards the requirement.
    // 40 lines: with fewer, the table order may hide a missing tiebreaker
    let names: Vec<String> = (1..=40).map(|n| format!("ingrédient {n}")).collect();
    let new: Vec<NewIngredient> = names
        .iter()
        .map(|name| NewIngredient {
            name,
            quantity: Some(1.0),
            unit: None,
        })
        .collect();
    let saved = save_recipe(&pool, 777, Some("fr"), "texte", "Crêpes", &new).await?;
    let before = get_recipe_ingredients(&pool, 777, saved.recipe_id).await?;
    let ids: Vec<i64> = before.iter().map(|ingredient| ingredient.id).collect();

    // Editing the second and the first ingredient must not move them
    for id in [ids[1], ids[4], ids[0]] {
        apply_ingredient_changes(
            &pool,
            777,
            saved.recipe_id,
            Some("fr"),
            &[IngredientUpdate {
                id,
                ingredient: NewIngredient {
                    name: "modifié",
                    quantity: Some(2.0),
                    unit: Some("g"),
                },
            }],
            &[],
            &[],
        )
        .await?;
    }
    let after: Vec<i64> = get_recipe_ingredients(&pool, 777, saved.recipe_id)
        .await?
        .iter()
        .map(|ingredient| ingredient.id)
        .collect();
    assert_eq!(after, ids);
    Ok(())
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn chat_messages_are_taken_once_per_chat_and_kind(pool: PgPool) -> Result<()> {
    init_database_schema(&pool).await?;
    record_chat_message(&pool, 42, 5, "transient", None).await?;
    record_chat_message(&pool, 42, 6, "transient", None).await?;
    record_chat_message(&pool, 42, 6, "transient", None).await?; // recorded twice: one row
    record_chat_message(&pool, 42, 1, "home", None).await?;
    record_chat_message(&pool, 7, 9, "transient", None).await?;

    let ids = |messages: Vec<ChatMessage>| -> Vec<i32> {
        messages.iter().map(|message| message.message_id).collect()
    };
    // A command ends the action: its messages only, the home message stays recorded
    assert_eq!(
        ids(take_chat_messages_except(&pool, 42, &["transient"], None).await?),
        vec![5, 6]
    );
    assert!(
        take_chat_messages_except(&pool, 42, &["transient"], None)
            .await?
            .is_empty(),
        "taken once"
    );
    assert_eq!(
        ids(take_chat_messages_except(&pool, 42, &["transient", "home"], None).await?),
        vec![1]
    );
    // Other chats are untouched
    assert_eq!(
        ids(take_chat_messages_except(&pool, 7, &["transient"], None).await?),
        vec![9]
    );

    // A forgotten message stays in the chat; recording again changes the kind
    record_chat_message(&pool, 42, 10, "transient", None).await?;
    record_chat_message(&pool, 42, 11, "transient", None).await?;
    forget_chat_message(&pool, 42, 10).await?;
    record_chat_message(&pool, 42, 11, "home", None).await?;
    assert!(
        take_chat_messages_except(&pool, 42, &["transient"], None)
            .await?
            .is_empty()
    );
    assert_eq!(
        ids(take_chat_messages_except(&pool, 42, &["home"], None).await?),
        vec![11]
    );

    // A list turned into a card stays recorded, as the card; the other lists are taken
    record_chat_message(&pool, 42, 20, "list", None).await?;
    record_chat_message(&pool, 42, 21, "list", None).await?;
    assert_eq!(
        chat_message_kind(&pool, 42, 20).await?.as_deref(),
        Some("list")
    );
    record_chat_message(&pool, 42, 20, "active_card", Some(3)).await?;
    assert_eq!(
        ids(take_chat_messages_except(&pool, 42, &["list", "active_card"], Some(20)).await?),
        vec![21]
    );
    assert_eq!(
        chat_message_kind(&pool, 42, 20).await?.as_deref(),
        Some("active_card")
    );
    assert_eq!(chat_message_kind(&pool, 42, 21).await?, None);
    assert_eq!(
        latest_recipe_message(&pool, 42, "active_card").await?,
        Some(3)
    );
    assert_eq!(latest_recipe_message(&pool, 7, "active_card").await?, None);
    record_chat_message(&pool, 42, 30, "transient", Some(5)).await?;
    record_chat_message(&pool, 42, 31, "transient", None).await?;
    assert_eq!(
        latest_recipe_message(&pool, 42, "transient").await?,
        Some(5),
        "the newest with a recipe"
    );

    // Messages of older versions were never recorded
    record_chat_message(&pool, 42, 12, "list", None).await?;
    assert!(is_chat_message_recorded(&pool, 42, 12).await?);
    assert!(!is_chat_message_recorded(&pool, 42, 13).await?);
    assert!(!is_chat_message_recorded(&pool, 7, 12).await?, "per chat");
    Ok(())
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn chat_messages_older_than_48_hours_are_not_deletable(pool: PgPool) -> Result<()> {
    init_database_schema(&pool).await?;
    record_chat_message(&pool, 42, 5, "transient", None).await?;
    record_chat_message(&pool, 42, 6, "transient", None).await?;
    sqlx::query(
        "UPDATE chat_messages SET sent_at = sent_at - INTERVAL '49 hours' WHERE message_id = 5",
    )
    .execute(&pool)
    .await?;
    let taken = take_chat_messages_except(&pool, 42, &["transient"], None).await?;
    assert_eq!(
        taken,
        vec![
            ChatMessage {
                message_id: 5,
                kind: "transient".to_string(),
                recipe_id: None,
                deletable: false,
                scale: None,
            },
            ChatMessage {
                message_id: 6,
                kind: "transient".to_string(),
                recipe_id: None,
                deletable: true,
                scale: None,
            },
        ]
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn recipe_cards_are_found_per_chat_and_recipe(pool: PgPool) -> Result<()> {
    init_database_schema(&pool).await?;
    record_chat_message(&pool, 42, 20, "card", Some(7)).await?;
    record_chat_message(&pool, 42, 21, "card", Some(8)).await?;
    record_chat_message(&pool, 42, 25, "card", Some(7)).await?;
    record_chat_message(&pool, 9, 30, "card", Some(7)).await?;
    record_chat_message(&pool, 42, 26, "transient", None).await?;

    let ids = |messages: Vec<ChatMessage>| -> Vec<i32> {
        messages.iter().map(|message| message.message_id).collect()
    };
    assert_eq!(
        ids(find_recipe_messages(&pool, 42, &["card"], 7).await?),
        vec![20, 25]
    );
    // Finding does not take: they are still recorded
    assert_eq!(
        ids(find_recipe_messages(&pool, 42, &["card"], 7).await?),
        vec![20, 25]
    );
    assert_eq!(
        ids(find_recipe_messages(&pool, 9, &["card"], 7).await?),
        vec![30]
    );

    // A transient message turned into a card (the editing view kept as the card)
    record_chat_message(&pool, 42, 26, "card", Some(8)).await?;
    assert_eq!(
        ids(find_recipe_messages(&pool, 42, &["card"], 8).await?),
        vec![21, 26]
    );
    assert!(
        take_chat_messages_except(&pool, 42, &["transient"], None)
            .await?
            .is_empty()
    );
    Ok(())
}

#[test]
fn duplicate_recipe_names_get_the_first_free_number() {
    let taken = |names: &[&str]| {
        names
            .iter()
            .map(|name| name.to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(unique_recipe_name("Tarte", &taken(&["Crêpes"])), "Tarte");
    assert_eq!(unique_recipe_name("Tarte", &taken(&["Tarte"])), "Tarte (2)");
    assert_eq!(
        unique_recipe_name("Tarte", &taken(&["Tarte", "Tarte (2)", "Tarte (4)"])),
        "Tarte (3)"
    );
    let long = "é".repeat(127); // 254 bytes
    let numbered = unique_recipe_name(&long, std::slice::from_ref(&long));
    assert!(numbered.len() <= 255, "{}", numbered.len());
    assert!(numbered.ends_with(" (2)"));
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn a_second_recipe_with_the_same_name_is_numbered(pool: PgPool) -> Result<()> {
    init_database_schema(&pool).await?;
    let none: [NewIngredient; 0] = [];
    let first = save_recipe(&pool, 55, Some("fr"), "texte", "Tarte", &none).await?;
    let second = save_recipe(&pool, 55, Some("fr"), "texte", "Tarte", &none).await?;
    let other_user = save_recipe(&pool, 66, Some("fr"), "texte", "Tarte", &none).await?;
    assert_eq!(first.name, "Tarte");
    assert_eq!(second.name, "Tarte (2)");
    assert_eq!(other_user.name, "Tarte", "names are numbered per user");

    let crepes = save_recipe(&pool, 55, Some("fr"), "texte", "Crêpes", &none).await?;
    assert_eq!(
        rename_recipe(&pool, 55, crepes.recipe_id, "Tarte")
            .await?
            .as_deref(),
        Some("Tarte (3)")
    );
    assert_eq!(
        rename_recipe(&pool, 55, second.recipe_id, "Tarte (2)")
            .await?
            .as_deref(),
        Some("Tarte (2)"),
        "renamed to its own name: unchanged"
    );
    assert_eq!(
        rename_recipe(&pool, 66, crepes.recipe_id, "Volée").await?,
        None
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn list_positions_follow_the_alphabetical_order(pool: PgPool) -> Result<()> {
    init_database_schema(&pool).await?;
    let mut ids = std::collections::HashMap::new();
    for name in ["Crumble", "abricots", "Malva pudding", "Éclair", "Zébu"] {
        let saved = save_recipe(&pool, 61, Some("fr"), "texte", name, &[]).await?;
        ids.insert(name, saved.recipe_id);
    }
    let unnamed = recipe_of(&pool, 61, "texte").await?;
    let other = save_recipe(&pool, 62, Some("fr"), "texte", "Abricots", &[]).await?;

    let position = |name| ids[name];
    assert_eq!(
        recipe_list_position(&pool, 61, position("abricots")).await?,
        Some(0)
    );
    assert_eq!(
        recipe_list_position(&pool, 61, position("Éclair")).await?,
        Some(2)
    );
    assert_eq!(
        recipe_list_position(&pool, 61, position("Zébu")).await?,
        Some(4)
    );
    assert_eq!(
        recipe_list_position(&pool, 61, unnamed).await?,
        None,
        "unnamed: not listed"
    );
    assert_eq!(
        recipe_list_position(&pool, 61, other.recipe_id).await?,
        None,
        "another user's"
    );
    // A deleted "Flan" would come after Éclair
    assert_eq!(name_list_position(&pool, 61, "Flan").await?, 3);
    assert_eq!(name_list_position(&pool, 61, "Aaa").await?, 0);
    assert_eq!(name_list_position(&pool, 61, "Zz").await?, 5);
    Ok(())
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn a_photo_in_parts_becomes_linked_recipes(pool: PgPool) -> Result<()> {
    init_database_schema(&pool).await?;
    let ingredient = |name| NewIngredient {
        name,
        quantity: Some(1.0),
        unit: None,
    };
    // An earlier "Malva pudding (sauce)": the new one is numbered
    save_recipe(&pool, 51, Some("fr"), "texte", "Malva pudding (sauce)", &[]).await?;
    let parts = [
        RecipePart {
            name: "Malva pudding".to_string(),
            ingredients: vec![ingredient("sucre"), ingredient("œufs")],
        },
        RecipePart {
            name: "Malva pudding (sauce)".to_string(),
            ingredients: vec![ingredient("crème")],
        },
        RecipePart {
            name: "Malva pudding (glaçage)".to_string(),
            ingredients: vec![ingredient("sucre glace")],
        },
    ];
    let saved = save_recipe_parts(&pool, 51, Some("fr"), "texte", &parts).await?;
    let names: Vec<&str> = saved.iter().map(|recipe| recipe.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "Malva pudding",
            "Malva pudding (sauce) (2)",
            "Malva pudding (glaçage)"
        ]
    );
    let linked_names = |recipe| {
        let pool = pool.clone();
        async move {
            Ok::<Vec<String>, anyhow::Error>(
                linked_recipes(&pool, 51, recipe)
                    .await?
                    .into_iter()
                    .map(|recipe| recipe.name)
                    .collect(),
            )
        }
    };
    assert_eq!(
        linked_names(saved[0].recipe_id).await?,
        ["Malva pudding (glaçage)", "Malva pudding (sauce) (2)"],
        "alphabetical"
    );
    assert_eq!(
        linked_names(saved[1].recipe_id).await?,
        ["Malva pudding", "Malva pudding (glaçage)"],
        "both ways, between every part"
    );
    let ingredients = get_recipe_ingredients(&pool, 51, saved[1].recipe_id).await?;
    assert_eq!(ingredients.len(), 1);
    assert_eq!(ingredients[0].name, "crème");
    assert!(
        linked_recipes(&pool, 52, saved[0].recipe_id)
            .await?
            .is_empty(),
        "another user sees no link"
    );

    // Deleting one recipe deletes only it, and its links
    assert!(delete_recipe(&pool, 51, saved[2].recipe_id).await?);
    assert_eq!(
        linked_names(saved[0].recipe_id).await?,
        ["Malva pudding (sauce) (2)"]
    );
    assert!(
        read_recipe_with_name(&pool, 51, saved[1].recipe_id)
            .await?
            .is_some()
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn the_unit_view_is_saved_per_user_french_by_default(pool: PgPool) -> Result<()> {
    use just_ingredients::unit_view::UnitView;
    init_database_schema(&pool).await?;
    assert_eq!(
        unit_view(&pool, 31).await?,
        UnitView::French,
        "unknown user"
    );
    // A user without recipes yet is created
    set_unit_view(&pool, 31, Some("fr"), UnitView::Weight).await?;
    assert_eq!(unit_view(&pool, 31).await?, UnitView::Weight);
    // A user with recipes keeps them and changes view
    save_recipe(&pool, 32, Some("en"), "texte", "Pain", &[]).await?;
    assert_eq!(unit_view(&pool, 32).await?, UnitView::French);
    set_unit_view(&pool, 32, Some("en"), UnitView::Us).await?;
    set_unit_view(&pool, 32, Some("en"), UnitView::Recipe).await?;
    assert_eq!(unit_view(&pool, 32).await?, UnitView::Recipe);
    assert_eq!(unit_view(&pool, 31).await?, UnitView::Weight, "per user");
    assert_eq!(get_user_recipes_alphabetical(&pool, 32, 10, 0).await?.1, 1);
    Ok(())
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn units_saved_before_normalization_are_rewritten_once(pool: PgPool) -> Result<()> {
    init_database_schema(&pool).await?;
    // The spellings found in production on 2026-10-29, saved as they were then
    let saved: [(&str, Option<f64>, Option<&str>); 15] = [
        ("farine", Some(250.0), Some("g")),
        ("sucre", Some(5.0), Some("G")),
        ("beurre", Some(50.0), Some("gram")),
        ("chocolat", Some(100.0), Some("gr")),
        ("lait", Some(8.0), Some("cl")),
        ("eau", Some(1.5), Some("litres")),
        ("crème", Some(2.5), Some("dl")),
        ("sel", Some(1.0), Some("cuillère à café")),
        ("huile", Some(2.0), Some("cuillères à soupe")),
        ("sel", Some(1.0), Some("PINCÉES")),
        ("levure", Some(1.0), Some("SACHET")),
        ("œufs", Some(3.0), None),
        ("eau", Some(2.0), Some("")),
        ("lait", None, Some("cl")),
        ("crème", Some(0.333), Some("cl")),
    ];
    let ingredients: Vec<NewIngredient<'_>> = saved
        .iter()
        .map(|(name, quantity, unit)| NewIngredient {
            name,
            quantity: *quantity,
            unit: *unit,
        })
        .collect();
    let recipe = save_recipe(&pool, 99, Some("fr"), "texte", "Gâteau", &ingredients).await?;

    assert_eq!(
        normalize_saved_units(&pool).await?,
        13,
        "all but g and no unit; a blank unit becomes none"
    );
    let after: Vec<(Option<f64>, Option<String>)> =
        get_recipe_ingredients(&pool, 99, recipe.recipe_id)
            .await?
            .into_iter()
            .map(|ingredient| (ingredient.quantity, ingredient.unit))
            .collect();
    let expected: Vec<(Option<f64>, Option<String>)> = [
        (Some(250.0), Some("g")),
        (Some(5.0), Some("g")),
        (Some(50.0), Some("g")),
        (Some(100.0), Some("g")),
        (Some(80.0), Some("ml")),
        (Some(1.5), Some("l")),
        (Some(250.0), Some("ml")),
        (Some(1.0), Some("tsp")),
        (Some(2.0), Some("tbsp")),
        (Some(1.0), Some("pincées")),
        (Some(1.0), Some("sachet")),
        (Some(3.0), None),
        (Some(2.0), None),
        (None, Some("ml")),
        (Some(3.33), Some("ml")),
    ]
    .into_iter()
    .map(|(quantity, unit)| (quantity, unit.map(str::to_string)))
    .collect();
    assert_eq!(after, expected);
    assert_eq!(normalize_saved_units(&pool).await?, 0, "idempotent");
    Ok(())
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn duplicate_names_are_numbered_without_new_collisions(pool: PgPool) -> Result<()> {
    init_database_schema(&pool).await?;
    // Duplicates made by older versions (update_recipe_name does not number), next to an
    // existing "Recipe (2)" that a naive numbering would collide with
    let mut ids = Vec::new();
    for name in ["Recipe", "Recipe", "Recipe (2)", "Recipe"] {
        let id = recipe_of(&pool, 77, "texte").await?;
        update_recipe_name(&pool, 77, id, name).await?;
        ids.push(id);
    }
    let other = recipe_of(&pool, 88, "texte").await?;
    update_recipe_name(&pool, 88, other, "Recipe").await?;

    assert_eq!(number_duplicate_recipe_names(&pool).await?, 2);
    let mut names = Vec::new();
    for id in &ids {
        let recipe = read_recipe_with_name(&pool, 77, *id).await?;
        names.push(recipe.and_then(|r| r.recipe_name));
    }
    assert_eq!(
        names,
        vec![
            Some("Recipe".to_string()),
            Some("Recipe (3)".to_string()),
            Some("Recipe (2)".to_string()),
            Some("Recipe (4)".to_string()),
        ],
        "the oldest keeps its name, the others take the first free numbers"
    );
    let other_name = read_recipe_with_name(&pool, 88, other)
        .await?
        .and_then(|r| r.recipe_name);
    assert_eq!(
        other_name.as_deref(),
        Some("Recipe"),
        "another user's recipe is not numbered"
    );
    assert_eq!(number_duplicate_recipe_names(&pool).await?, 0, "idempotent");
    Ok(())
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn search_finds_names_and_ingredients_of_the_user_only(pool: PgPool) -> Result<()> {
    init_database_schema(&pool).await?;
    let ingredient = |name| NewIngredient {
        name,
        quantity: Some(1.0),
        unit: None,
    };
    save_recipe(
        &pool,
        5,
        Some("fr"),
        "t",
        "Crème brûlée",
        &[ingredient("œufs"), ingredient("sucre")],
    )
    .await?;
    save_recipe(
        &pool,
        5,
        Some("fr"),
        "t",
        "Pain",
        &[ingredient("farine"), ingredient("eau")],
    )
    .await?;
    save_recipe(&pool, 5, Some("fr"), "t", "Riz au lait", &[]).await?;
    save_recipe(
        &pool,
        6,
        Some("fr"),
        "t",
        "Crème anglaise",
        &[ingredient("farine")],
    )
    .await?;

    let recipes = searchable_recipes(&pool, 5).await?;
    assert_eq!(
        recipes.len(),
        3,
        "the user's recipes only, also without ingredients"
    );
    let names = |query: &str| -> Vec<String> {
        just_ingredients::search::search(&recipes, query)
            .iter()
            .map(|recipe| recipe.name.clone())
            .collect()
    };
    assert_eq!(names("creme"), vec!["Crème brûlée"]);
    assert_eq!(names("farine"), vec!["Pain"], "by ingredient");
    assert_eq!(names("riz"), vec!["Riz au lait"]);
    assert!(
        names("anglaise").is_empty(),
        "another user's recipe never appears"
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn visits_and_daily_usage_are_recorded(pool: PgPool) -> Result<()> {
    init_database_schema(&pool).await?;
    let today = just_ingredients::observability::usage::today();
    let active_today = |pool: PgPool| async move {
        sqlx::query_scalar::<_, i64>("SELECT active_users FROM usage_days WHERE day = $1")
            .bind(today)
            .fetch_optional(&pool)
            .await
    };

    // A first visit creates the user and counts them once for the day
    record_user_seen(&pool, 1, Some("fr")).await?;
    record_user_seen(&pool, 1, Some("fr")).await?;
    record_user_seen(&pool, 2, None).await?;
    assert_eq!(active_today(pool.clone()).await?, Some(2));
    // Back after a day away: counted again today
    sqlx::query("UPDATE users SET last_seen_at = now() - interval '2 days' WHERE telegram_id = 1")
        .execute(&pool)
        .await?;
    record_user_seen(&pool, 1, Some("fr")).await?;
    assert_eq!(active_today(pool.clone()).await?, Some(3));

    let counts = UsageCounts {
        photos_read: 2,
        photos_failed: 1,
        recipes_created: 3,
        gemini_calls: 3,
        gemini_failures: 1,
        gemini_cost_micro_usd: 1500,
    };
    add_usage(&pool, today, &counts).await?;
    add_usage(&pool, today, &counts).await?;

    let totals = usage_totals(&pool).await?;
    assert_eq!(
        totals,
        UsageTotals {
            users_last_day: 2,
            users_last_week: 2,
            users: 2,
            recipes: 0
        }
    );

    let mut twice = counts;
    twice += counts;
    let all = usage_summary(&pool, None, today).await?;
    assert_eq!(all.counts, twice);
    assert_eq!((all.active_users, all.new_users, all.users), (2, 2, 2));
    let week = usage_summary(&pool, today.checked_sub_days(chrono::Days::new(6)), today).await?;
    assert_eq!(week.counts, twice);
    assert_eq!(app_state(&pool, "release").await?, None);
    set_app_state(&pool, "release", "a").await?;
    set_app_state(&pool, "release", "b").await?;
    assert_eq!(app_state(&pool, "release").await?.as_deref(), Some("b"));

    let tomorrow = today.succ_opt().unwrap_or(today);
    let later = usage_summary(&pool, Some(tomorrow), tomorrow).await?;
    assert_eq!(later.counts, UsageCounts::default());
    assert_eq!(
        (later.active_users, later.new_users, later.users),
        (0, 0, 2)
    );
    Ok(())
}

/// A running action is kept in `dialogues` (backlog IMP-022): written by one storage, it is read
/// by the next one, as after a deploy or a restart.
#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn test_dialogue_storage_survives_a_restart(pool: PgPool) -> Result<()> {
    init_database_schema(&pool).await?;
    test_dialogue_storage_survives_a_restart_impl(&pool).await
}

async fn test_dialogue_storage_survives_a_restart_impl(pool: &PgPool) -> Result<()> {
    use anyhow::Context;
    use just_ingredients::dialogue::{RecipeDialogue, RecipeDialogueState};
    use just_ingredients::dialogue_storage::PgDialogueStorage;
    use teloxide::types::ChatId;

    let review = RecipeDialogueState::ReviewIngredients {
        recipe_name: "Tarte".to_string(),
        ingredients: vec![just_ingredients::MeasurementMatch {
            quantity: "1 1/2".to_string(),
            measurement: Some("cup".to_string()),
            ingredient_name: "farine « T55 »".to_string(),
            line_number: 0,
            start_pos: 0,
            end_pos: 16,
            requires_quantity_confirmation: true,
            section: Some("Pour la pâte".to_string()),
        }],
        language_code: Some("fr".to_string()),
        message_id: Some(42),
        extracted_text: "1 1/2 cup farine « T55 »\n".to_string(),
        recipe_name_from_caption: Some("Tarte".to_string()),
        open_menu: None,
    };

    let dialogue = RecipeDialogue::new(PgDialogueStorage::new(pool.clone()), ChatId(42));
    assert!(dialogue.get().await?.is_none());
    dialogue.update(review.clone()).await?;

    let after_restart = RecipeDialogue::new(PgDialogueStorage::new(pool.clone()), ChatId(42));
    let read = after_restart
        .get()
        .await?
        .context("the review survives a restart")?;
    assert_eq!(serde_json::to_value(&read)?, serde_json::to_value(&review)?);

    // Each chat has its own state
    let other_chat = RecipeDialogue::new(PgDialogueStorage::new(pool.clone()), ChatId(7));
    assert!(other_chat.get().await?.is_none());

    // A new state replaces the previous one; ending the action removes it, and ending it again
    // is not an error
    after_restart
        .update(RecipeDialogueState::RenamingRecipe {
            recipe_id: 3,
            current_name: "Tarte".to_string(),
            language_code: None,
        })
        .await?;
    assert!(matches!(
        dialogue.get().await?,
        Some(RecipeDialogueState::RenamingRecipe { recipe_id: 3, .. })
    ));
    dialogue.exit().await?;
    assert!(dialogue.get().await?.is_none());
    dialogue.exit().await?;

    Ok(())
}

/// At startup, after a deploy (this version ran a moment ago): a state left for over 48 hours is
/// gone, the others are resumed; a state that no longer reads, written by another version, is
/// dropped; a state keeps a `\u0000` read from a photo.
#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn test_dialogue_storage_expiry(pool: PgPool) -> Result<()> {
    init_database_schema(&pool).await?;
    test_dialogue_storage_expiry_impl(&pool).await
}

async fn test_dialogue_storage_expiry_impl(pool: &PgPool) -> Result<()> {
    use just_ingredients::dialogue::{RecipeDialogue, RecipeDialogueState};
    use just_ingredients::dialogue_storage::PgDialogueStorage;
    use teloxide::types::ChatId;

    let storage = PgDialogueStorage::new(pool.clone());
    storage.mark_alive().await?;
    let renaming = || RecipeDialogueState::RenamingRecipe {
        recipe_id: 1,
        current_name: "Tarte".to_string(),
        language_code: Some("fr".to_string()),
    };
    let old = RecipeDialogue::new(storage.clone(), ChatId(1));
    let fresh = RecipeDialogue::new(storage.clone(), ChatId(2));
    old.update(renaming()).await?;
    fresh.update(renaming()).await?;
    sqlx::query("UPDATE dialogues SET updated_at = now() - interval '49 hours' WHERE chat_id = 1")
        .execute(pool)
        .await?;

    assert!(old.get().await?.is_none(), "over 48 hours");
    assert!(fresh.get().await?.is_some());
    assert_eq!(storage.start().await?, 1, "the expired state goes");
    assert_eq!(storage.start().await?, 0);
    assert!(fresh.get().await?.is_some(), "resumed after a deploy");

    sqlx::query(
        r#"INSERT INTO dialogues (chat_id, state) VALUES (3, '{"RemovedState": {"x": 1}}')"#,
    )
    .execute(pool)
    .await?;
    let unreadable = RecipeDialogue::new(storage.clone(), ChatId(3));
    assert!(unreadable.get().await?.is_none());
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM dialogues WHERE chat_id = 3")
        .fetch_one(pool)
        .await?;
    assert_eq!(left, 0, "the unreadable state is deleted");

    // `jsonb` would refuse it
    let with_nul = RecipeDialogueState::WaitingForRecipeNameAfterConfirm {
        ingredients: Vec::new(),
        language_code: None,
        extracted_text: "200 g\u{0} farine".to_string(),
        recipe_name_from_caption: None,
        message_id: None,
    };
    let review = RecipeDialogue::new(storage.clone(), ChatId(4));
    review.update(with_nul).await?;
    assert!(matches!(
        review.get().await?,
        Some(RecipeDialogueState::WaitingForRecipeNameAfterConfirm { extracted_text, .. })
            if extracted_text == "200 g\u{0} farine"
    ));

    Ok(())
}

/// The states are not resumed after a gap: an older version keeping them in memory may have run
/// meanwhile (an automatic rollback), and the user may have started over. The first start of the
/// version that keeps them drops whatever is there.
#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn test_dialogue_storage_not_resumed_after_a_gap(pool: PgPool) -> Result<()> {
    init_database_schema(&pool).await?;
    test_dialogue_storage_not_resumed_after_a_gap_impl(&pool).await
}

async fn test_dialogue_storage_not_resumed_after_a_gap_impl(pool: &PgPool) -> Result<()> {
    use just_ingredients::dialogue::{RecipeDialogue, RecipeDialogueState};
    use just_ingredients::dialogue_storage::PgDialogueStorage;
    use teloxide::types::ChatId;

    let storage = PgDialogueStorage::new(pool.clone());
    let renaming = || RecipeDialogueState::RenamingRecipe {
        recipe_id: 1,
        current_name: "Tarte".to_string(),
        language_code: None,
    };
    // Never noted: the first start
    RecipeDialogue::new(storage.clone(), ChatId(1))
        .update(renaming())
        .await?;
    assert_eq!(storage.start().await?, 1);

    // Noted 11 minutes ago, then a start
    RecipeDialogue::new(storage.clone(), ChatId(1))
        .update(renaming())
        .await?;
    RecipeDialogue::new(storage.clone(), ChatId(2))
        .update(renaming())
        .await?;
    sqlx::query(
        "UPDATE app_state SET updated_at = now() - interval '11 minutes' WHERE key = 'dialogues_alive'",
    )
    .execute(pool)
    .await?;
    assert_eq!(storage.start().await?, 2);
    assert!(
        RecipeDialogue::new(storage.clone(), ChatId(2))
            .get()
            .await?
            .is_none()
    );

    // The start noted it: a restart right after resumes
    RecipeDialogue::new(storage.clone(), ChatId(2))
        .update(renaming())
        .await?;
    assert_eq!(storage.start().await?, 0);

    Ok(())
}

/// Turns a database migrated by sqlx into one the former system left at `version`: no
/// `_sqlx_migrations`, the versions in `schema_migrations`.
async fn make_legacy(pool: &PgPool, version: i32) -> Result<()> {
    sqlx::query("DROP TABLE _sqlx_migrations")
        .execute(pool)
        .await?;
    sqlx::query(
        "CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY, name TEXT NOT NULL, \
         applied_at TIMESTAMPTZ DEFAULT NOW())",
    )
    .execute(pool)
    .await?;
    for v in 1..=version {
        sqlx::query("INSERT INTO schema_migrations (version, name) VALUES ($1, 'legacy')")
            .bind(v)
            .execute(pool)
            .await?;
    }
    Ok(())
}

/// A database the former system left at version 8 (production, staging): its versions are
/// adopted by sqlx, nothing runs again, and schema_migrations stays for an older release.
#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn test_legacy_migrations_are_adopted(pool: PgPool) -> Result<()> {
    init_database_schema(&pool).await?;
    migrations::undo_to(&pool, 8).await?;
    make_legacy(&pool, 8).await?;

    init_database_schema(&pool).await?;
    let rows: Vec<(i64, i64)> =
        sqlx::query_as("SELECT version, execution_time FROM _sqlx_migrations ORDER BY version")
            .fetch_all(&pool)
            .await?;
    assert_eq!(
        rows.iter().map(|(v, _)| *v).collect::<Vec<_>>(),
        (1..=18).collect::<Vec<_>>()
    );
    assert!(
        rows.iter()
            .filter(|(v, _)| *v <= 8)
            .all(|(_, time)| *time == 0),
        "adopted, not run"
    );
    assert!(
        rows.iter()
            .filter(|(v, _)| *v >= 9)
            .all(|(_, time)| *time > 0),
        "9 to 18 ran"
    );
    validate_database_schema(&pool).await?;
    let legacy: i64 = sqlx::query_scalar("SELECT count(*) FROM schema_migrations")
        .fetch_one(&pool)
        .await?;
    assert_eq!(legacy, 8, "kept for a release from before the switch");

    // A second start finds everything applied
    init_database_schema(&pool).await?;
    assert_eq!(migrations::current_version(&pool).await?, 18);
    Ok(())
}

/// A database the former system left at version 7: versions 1 to 7 are adopted, 8 runs.
#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn test_legacy_migrations_then_the_new_ones(pool: PgPool) -> Result<()> {
    init_database_schema(&pool).await?;
    migrations::undo_to(&pool, 7).await?;
    make_legacy(&pool, 7).await?;

    init_database_schema(&pool).await?;
    assert_eq!(migrations::current_version(&pool).await?, 18);
    validate_database_schema(&pool).await?;
    let run: i64 =
        sqlx::query_scalar("SELECT execution_time FROM _sqlx_migrations WHERE version = 8")
            .fetch_one(&pool)
            .await?;
    assert!(run > 0, "version 8 ran");
    Ok(())
}

/// After a rollback the database is ahead of the binary (a version it does not know is
/// applied): the release still starts, and changes nothing.
#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn test_a_database_ahead_of_the_binary_starts(pool: PgPool) -> Result<()> {
    init_database_schema(&pool).await?;
    sqlx::query(
        "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time) \
         VALUES (99, 'from a newer release', TRUE, '\\x00', 0)",
    )
    .execute(&pool)
    .await?;

    init_database_schema(&pool).await?;
    validate_database_schema(&pool).await?;
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM _sqlx_migrations")
        .fetch_one(&pool)
        .await?;
    assert_eq!(count, 19, "nothing applied or removed");
    Ok(())
}

/// A database left at version 8 with recipes whose owner has no `users` row (saved before users
/// were always created): migration 9 gives each owner a row, then adds the foreign key.
#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn test_owner_key_migration_adds_missing_users(pool: PgPool) -> Result<()> {
    init_database_schema(&pool).await?;
    migrations::undo_to(&pool, 8).await?;
    for owner in [501_i64, 501, 502] {
        sqlx::query("INSERT INTO recipes (telegram_id, content) VALUES ($1, 'orphan')")
            .bind(owner)
            .execute(&pool)
            .await?;
    }
    get_or_create_user(&pool, 503, Some("fr")).await?;

    init_database_schema(&pool).await?;
    assert_eq!(migrations::current_version(&pool).await?, 18);
    let owners: Vec<i64> = sqlx::query_scalar(
        "SELECT telegram_id FROM users WHERE telegram_id IN (501, 502, 503) ORDER BY telegram_id",
    )
    .fetch_all(&pool)
    .await?;
    assert_eq!(owners, vec![501, 502, 503], "one row per owner, none twice");
    let recipes: i64 = sqlx::query_scalar("SELECT count(*) FROM recipes")
        .fetch_one(&pool)
        .await?;
    assert_eq!(recipes, 3, "no recipe lost");
    Ok(())
}

/// With the foreign key, a recipe of nobody is refused; a recipe of a known user is not.
#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn test_recipe_needs_its_owner(pool: PgPool) -> Result<()> {
    init_database_schema(&pool).await?;
    assert!(
        create_recipe(&pool, 9_001, "no owner").await.is_err(),
        "no users row for 9001"
    );
    get_or_create_user(&pool, 9_001, Some("fr")).await?;
    create_recipe(&pool, 9_001, "with its owner").await?;
    Ok(())
}

/// A recipe's note (migration 10): written, replaced and cleared by its owner only, read with
/// the recipe; the database refuses a note over 300 characters (the bot's limit is 200).
#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn test_recipe_note(pool: PgPool) -> Result<()> {
    init_database_schema(&pool).await?;
    let (recipe_id, _) = create_recipe_with_ingredient(&pool, OWNER_A, "Gratin").await?;
    get_or_create_user(&pool, OTHER_B, Some("en")).await?;
    let note = |owner: i64| {
        let pool = pool.clone();
        async move {
            Ok::<_, anyhow::Error>(
                read_recipe_with_name(&pool, owner, recipe_id)
                    .await?
                    .and_then(|recipe| recipe.note),
            )
        }
    };
    assert_eq!(note(OWNER_A).await?, None, "no note by default");

    assert!(set_recipe_note(&pool, OWNER_A, recipe_id, Some("Four 180 °C")).await?);
    assert_eq!(note(OWNER_A).await?.as_deref(), Some("Four 180 °C"));
    assert!(set_recipe_note(&pool, OWNER_A, recipe_id, Some("Four 200 °C")).await?);
    assert_eq!(
        note(OWNER_A).await?.as_deref(),
        Some("Four 200 °C"),
        "replaced"
    );

    // Another user's write changes nothing and reports it
    assert!(!set_recipe_note(&pool, OTHER_B, recipe_id, Some("Mine now")).await?);
    assert!(!set_recipe_note(&pool, OTHER_B, recipe_id, None).await?);
    assert_eq!(note(OWNER_A).await?.as_deref(), Some("Four 200 °C"));
    // A recipe that does not exist
    assert!(!set_recipe_note(&pool, OWNER_A, recipe_id + 1000, Some("x")).await?);

    // Quotes and markup are data
    let odd = "'; DROP TABLE recipes; -- <b>&</b>";
    assert!(set_recipe_note(&pool, OWNER_A, recipe_id, Some(odd)).await?);
    assert_eq!(note(OWNER_A).await?.as_deref(), Some(odd));

    // The constraint: 300 characters (not bytes) pass, 301 do not
    let long = "é".repeat(300);
    assert!(set_recipe_note(&pool, OWNER_A, recipe_id, Some(&long)).await?);
    assert!(
        set_recipe_note(&pool, OWNER_A, recipe_id, Some(&"é".repeat(301)))
            .await
            .is_err()
    );
    assert_eq!(
        note(OWNER_A).await?.as_deref(),
        Some(long.as_str()),
        "unchanged"
    );

    assert!(set_recipe_note(&pool, OWNER_A, recipe_id, None).await?);
    assert_eq!(note(OWNER_A).await?, None, "cleared");
    Ok(())
}

/// The token messages to mask: recorded as `secret`, sent over the delay ago, with their user's
/// language; other kinds and recent ones are left.
#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn secret_messages_are_due_after_the_delay(pool: PgPool) -> Result<()> {
    init_database_schema(&pool).await?;
    get_or_create_user(&pool, 71, Some("fr")).await?;
    record_chat_message(&pool, 71, 10, "secret", None).await?;
    record_chat_message(&pool, 71, 11, "secret", None).await?;
    record_chat_message(&pool, 71, 12, "transient", None).await?;
    record_chat_message(&pool, 72, 13, "secret", None).await?;
    sqlx::query(
        "UPDATE chat_messages SET sent_at = now() - interval '11 minutes' WHERE message_id <> 11",
    )
    .execute(&pool)
    .await?;

    let due = messages_older_than(&pool, "secret", 600).await?;
    assert_eq!(
        due,
        vec![(71, 10, Some("fr".to_string())), (72, 13, None)],
        "the recent one waits; other kinds are left; a chat without user has no language"
    );
    forget_chat_message(&pool, 71, 10).await?;
    assert_eq!(messages_older_than(&pool, "secret", 600).await?.len(), 1);

    // Given up after a week: only the old secret ones go
    sqlx::query(
        "UPDATE chat_messages SET sent_at = now() - interval '8 days' WHERE message_id IN (12, 13)",
    )
    .execute(&pool)
    .await?;
    assert_eq!(
        forget_messages_older_than(&pool, "secret", 7 * 86_400).await?,
        1
    );
    assert!(messages_older_than(&pool, "secret", 600).await?.is_empty());
    assert_eq!(
        chat_message_kind(&pool, 71, 12).await?.as_deref(),
        Some("transient"),
        "other kinds are kept"
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn test_recipe_updated_at_follows_every_change(pool: PgPool) -> Result<()> {
    init_database_schema(&pool).await?;
    let (cake, flour) = create_recipe_with_ingredient(&pool, 12345, "Cake").await?;
    let (bread, _) = create_recipe_with_ingredient(&pool, 12345, "Bread").await?;

    // Dates both recipes back, then tells whether a change moved `updated_at`
    async fn moved(pool: &PgPool, recipe_id: i64) -> Result<bool> {
        Ok(sqlx::query_scalar(
            "SELECT updated_at > TIMESTAMPTZ '2001-01-01' FROM recipes WHERE id = $1",
        )
        .bind(recipe_id)
        .fetch_one(pool)
        .await?)
    }
    async fn date_back(pool: &PgPool) -> Result<()> {
        sqlx::query("UPDATE recipes SET updated_at = TIMESTAMPTZ '2000-01-01'")
            .execute(pool)
            .await?;
        Ok(())
    }

    date_back(&pool).await?;
    assert!(
        !moved(&pool, cake).await?,
        "an update that sets the date keeps it"
    );

    assert!(update_recipe_name(&pool, 12345, cake, "Chocolate cake").await?);
    assert!(moved(&pool, cake).await?, "renamed");
    assert!(!moved(&pool, bread).await?, "another recipe is not touched");

    date_back(&pool).await?;
    set_recipe_note(&pool, 12345, cake, Some("180 °C")).await?;
    assert!(moved(&pool, cake).await?, "memo");

    date_back(&pool).await?;
    apply_ingredient_changes(
        &pool,
        12345,
        cake,
        Some("en"),
        &[IngredientUpdate {
            id: flour,
            ingredient: NewIngredient {
                name: "flour",
                quantity: Some(3.0),
                unit: Some("cups"),
            },
        }],
        &[],
        &[],
    )
    .await?;
    assert!(moved(&pool, cake).await?, "an ingredient changed");

    date_back(&pool).await?;
    apply_ingredient_changes(&pool, 12345, cake, Some("en"), &[], &[], &[flour]).await?;
    assert!(moved(&pool, cake).await?, "an ingredient removed");

    date_back(&pool).await?;
    let user = get_or_create_user(&pool, 12345, Some("en")).await?;
    create_ingredient(
        &pool,
        user.id,
        Some(cake),
        "eggs",
        Some(2.0),
        None,
        "2 eggs",
    )
    .await?;
    assert!(moved(&pool, cake).await?, "an ingredient added");

    date_back(&pool).await?;
    sqlx::query("INSERT INTO recipe_links (recipe_a, recipe_b) VALUES ($1, $2)")
        .bind(cake.min(bread))
        .bind(cake.max(bread))
        .execute(&pool)
        .await?;
    assert!(
        moved(&pool, cake).await? && moved(&pool, bread).await?,
        "linked"
    );

    date_back(&pool).await?;
    assert!(delete_recipe(&pool, 12345, bread).await?);
    assert!(moved(&pool, cake).await?, "its linked recipe is gone");
    Ok(())
}
