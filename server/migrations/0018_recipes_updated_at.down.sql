DROP TRIGGER IF EXISTS recipe_links_touch_recipes ON recipe_links;
DROP FUNCTION IF EXISTS recipe_links_touch_recipes();
DROP TRIGGER IF EXISTS ingredients_touch_recipe ON ingredients;
DROP FUNCTION IF EXISTS ingredients_touch_recipe();
DROP TRIGGER IF EXISTS recipes_updated_at ON recipes;
DROP FUNCTION IF EXISTS recipes_set_updated_at();
ALTER TABLE recipes DROP COLUMN IF EXISTS updated_at;
