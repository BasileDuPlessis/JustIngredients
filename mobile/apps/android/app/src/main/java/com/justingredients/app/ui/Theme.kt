package com.justingredients.app.ui

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable

/**
 * The colours of design/tokens.json (Tokens.kt), light or dark as the phone is. Always the
 * brand's: not the wallpaper's colours of Android 12+ (owner's choice, M9), so that both apps
 * look alike.
 */
@Composable
fun JustIngredientsTheme(content: @Composable () -> Unit) {
    MaterialTheme(colorScheme = if (isSystemInDarkTheme()) DarkColors else LightColors, content = content)
}
