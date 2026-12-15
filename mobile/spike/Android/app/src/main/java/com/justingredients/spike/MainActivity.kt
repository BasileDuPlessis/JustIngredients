package com.justingredients.spike

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle

private const val BASE_URL = "http://10.0.2.2:8787" // the host's localhost, seen from the emulator

class MainActivity : ComponentActivity() {
    private val core by lazy { Core(filesDir.resolve("cache.sqlite").path) }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent { MaterialTheme { RecipeListScreen(core) } }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun RecipeListScreen(core: Core) {
    val view by core.view.collectAsStateWithLifecycle()
    var menu by remember { mutableStateOf(false) }
    fun open(delay: UInt) = core.send(Event.Open(OpenRequest(BASE_URL, delay)))
    LaunchedEffect(Unit) { open(0u) }

    Scaffold(
        topBar = {
            TopAppBar(title = { Text("Recettes") }, actions = {
                TextButton(onClick = { menu = true }) { Text("Essais") }
                DropdownMenu(expanded = menu, onDismissRequest = { menu = false }) {
                    DropdownMenuItem(text = { Text("Ouvrir") }, onClick = { menu = false; open(0u) })
                    DropdownMenuItem(text = { Text("Ouvrir lent (3 s)") }, onClick = { menu = false; open(3000u) })
                    DropdownMenuItem(text = { Text("Quitter l'écran") }, onClick = { menu = false; core.send(Event.Leave) })
                    DropdownMenuItem(text = { Text("Panique gardée") }, onClick = { menu = false; core.send(Event.Panic) })
                    DropdownMenuItem(text = { Text("Panique non gardée") }, onClick = { menu = false; core.panicUnguarded() })
                }
            })
        },
        bottomBar = {
            Text(
                "Source : ${view.source} · périmées ignorées : ${view.staleIgnored}",
                modifier = Modifier.padding(16.dp),
                style = MaterialTheme.typography.bodySmall,
            )
        },
    ) { padding ->
        Box(Modifier.padding(padding).fillMaxSize()) {
            if (!view.screenOpen) {
                Text("Écran quitté", Modifier.align(Alignment.Center))
            } else {
                LazyColumn {
                    view.banner?.let { item { Text(it, color = Color(0xFFE65100), modifier = Modifier.padding(16.dp)) } }
                    items(view.items, key = { it.id }) { item ->
                        Column(Modifier.padding(horizontal = 16.dp, vertical = 8.dp)) {
                            Text(item.title, style = MaterialTheme.typography.titleMedium)
                            Text(item.subtitle, style = MaterialTheme.typography.bodyMedium)
                        }
                    }
                }
                if (view.loading) CircularProgressIndicator(Modifier.align(Alignment.Center))
            }
        }
    }
}
