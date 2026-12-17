package com.justingredients.app.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.justingredients.app.R
import com.justingredients.core.Event
import com.justingredients.core.ListView

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ListScreen(view: ListView, send: (Event) -> Unit, openSettings: () -> Unit) {
    // The field keeps its own text (and cursor); each change goes to the core, which filters.
    var query by rememberSaveable { mutableStateOf(view.query) }
    val focus = LocalFocusManager.current
    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(stringResource(R.string.recipes_title)) },
                actions = {
                    IconButton(onClick = openSettings) {
                        Icon(painterResource(R.drawable.ic_settings), stringResource(R.string.settings))
                    }
                },
            )
        },
    ) { padding ->
        Column(Modifier.fillMaxSize().padding(padding)) {
            OutlinedTextField(
                value = query,
                onValueChange = {
                    query = it
                    send(Event.SetQuery(it))
                },
                label = { Text(stringResource(R.string.search_hint)) },
                singleLine = true,
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                keyboardActions = KeyboardActions(onSearch = {
                    focus.clearFocus()
                    send(Event.Search)
                }),
                modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp),
            )
            view.banner?.let { Banner(it) }
            PullToRefreshBox(
                isRefreshing = view.loading,
                onRefresh = { send(Event.Refresh) },
                modifier = Modifier.fillMaxSize(),
            ) {
                val empty = view.empty
                if (view.items.isEmpty() && empty != null) {
                    // Scrollable, so that the pull still works on an empty list.
                    LazyColumn(Modifier.fillMaxSize()) {
                        item {
                            Box(Modifier.fillMaxWidth().padding(32.dp), contentAlignment = Alignment.Center) {
                                Text(empty, style = MaterialTheme.typography.bodyLarge)
                            }
                        }
                    }
                } else {
                    LazyColumn(Modifier.fillMaxSize()) {
                        items(view.items, key = { it.id }) { item ->
                            ListItem(
                                headlineContent = { Text(item.name) },
                                supportingContent = item.memo?.let { memo ->
                                    { Text(memo, maxLines = 2, overflow = TextOverflow.Ellipsis) }
                                },
                                modifier = Modifier.clickable { send(Event.OpenRecipe(item.id)) },
                            )
                            HorizontalDivider()
                        }
                    }
                }
            }
        }
    }
}
