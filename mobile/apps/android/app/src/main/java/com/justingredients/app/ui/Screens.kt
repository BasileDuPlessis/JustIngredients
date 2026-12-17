package com.justingredients.app.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import com.justingredients.core.Event
import com.justingredients.core.Screen
import com.justingredients.core.ViewModel

/**
 * Which screen the view asks for. The recipes open above the list are the core's stack
 * (`recipes`, the last on top); only the settings screen is a shell matter.
 */
@Composable
fun JustIngredientsScreens(view: ViewModel, send: (Event) -> Unit) {
    var settingsOpen by rememberSaveable { mutableStateOf(false) }
    Surface(modifier = Modifier.fillMaxSize()) {
        when (view.screen) {
            Screen.STARTING -> Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                CircularProgressIndicator()
            }
            Screen.SIGNIN -> {
                LaunchedEffect(Unit) { settingsOpen = false }
                SignInScreen(view.signIn, send)
            }
            Screen.RECIPES -> {
                val top = view.recipes.lastOrNull()
                when {
                    top != null -> {
                        BackHandler { send(Event.LeaveRecipe) }
                        // Its own state per recipe: the scale field of the one below is not reused.
                        key(view.recipes.size, top.id) { RecipeScreen(top, send) }
                    }
                    settingsOpen -> {
                        BackHandler { settingsOpen = false }
                        SettingsScreen(view.settings, send, back = { settingsOpen = false })
                    }
                    else -> ListScreen(view.list, send, openSettings = { settingsOpen = true })
                }
            }
        }
    }
}
