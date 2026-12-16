-- When a recipe last changed, as the mobile app sees it (specs/tasks/mobile-app.md, M3): its
-- name, memo, ingredients or linked recipes. The app refreshes the recipes of its cache whose
-- `updated_at` moved. Kept by triggers, so that every write counts, whichever code makes it.
ALTER TABLE recipes ADD COLUMN IF NOT EXISTS updated_at TIMESTAMPTZ;
UPDATE recipes SET updated_at = COALESCE(created_at, now()) WHERE updated_at IS NULL;
ALTER TABLE recipes ALTER COLUMN updated_at SET DEFAULT now();
ALTER TABLE recipes ALTER COLUMN updated_at SET NOT NULL;

-- A change of the recipe's own row, unless the update sets `updated_at` itself (the triggers
-- below, and tests that date a recipe back)
CREATE OR REPLACE FUNCTION recipes_set_updated_at() RETURNS trigger AS $$
BEGIN
    IF NEW.updated_at IS NOT DISTINCT FROM OLD.updated_at THEN
        NEW.updated_at := now();
    END IF;
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS recipes_updated_at ON recipes;
CREATE TRIGGER recipes_updated_at
    BEFORE UPDATE ON recipes
    FOR EACH ROW EXECUTE FUNCTION recipes_set_updated_at();

-- An ingredient added, changed or removed: its recipe changed (both, if it moved)
CREATE OR REPLACE FUNCTION ingredients_touch_recipe() RETURNS trigger AS $$
BEGIN
    IF TG_OP IN ('UPDATE', 'DELETE') AND OLD.recipe_id IS NOT NULL THEN
        UPDATE recipes SET updated_at = now() WHERE id = OLD.recipe_id;
    END IF;
    IF TG_OP IN ('INSERT', 'UPDATE') AND NEW.recipe_id IS NOT NULL
        AND (TG_OP = 'INSERT' OR NEW.recipe_id IS DISTINCT FROM OLD.recipe_id) THEN
        UPDATE recipes SET updated_at = now() WHERE id = NEW.recipe_id;
    END IF;
    RETURN NULL;
END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS ingredients_touch_recipe ON ingredients;
CREATE TRIGGER ingredients_touch_recipe
    AFTER INSERT OR UPDATE OR DELETE ON ingredients
    FOR EACH ROW EXECUTE FUNCTION ingredients_touch_recipe();

-- A link made or undone: both recipes show it
CREATE OR REPLACE FUNCTION recipe_links_touch_recipes() RETURNS trigger AS $$
DECLARE
    link recipe_links%ROWTYPE;
BEGIN
    IF TG_OP = 'DELETE' THEN
        link := OLD;
    ELSE
        link := NEW;
    END IF;
    UPDATE recipes SET updated_at = now() WHERE id IN (link.recipe_a, link.recipe_b);
    RETURN NULL;
END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS recipe_links_touch_recipes ON recipe_links;
CREATE TRIGGER recipe_links_touch_recipes
    AFTER INSERT OR DELETE ON recipe_links
    FOR EACH ROW EXECUTE FUNCTION recipe_links_touch_recipes();
