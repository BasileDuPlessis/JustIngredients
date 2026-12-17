package com.justingredients.app.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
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
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import com.justingredients.app.R
import com.justingredients.core.Event
import com.justingredients.core.RecipeView
import com.justingredients.core.Units

/** The order of the unit views on screen, with their labels. */
val UNIT_LABELS = listOf(
    Units.RECIPE to R.string.units_recipe,
    Units.WEIGHT to R.string.units_weight,
    Units.FRENCH to R.string.units_french,
    Units.US to R.string.units_us,
)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun RecipeScreen(view: RecipeView, send: (Event) -> Unit) {
    var scale by rememberSaveable { mutableStateOf(view.scaleInput) }
    val focus = LocalFocusManager.current
    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(view.title, maxLines = 2) },
                navigationIcon = {
                    IconButton(onClick = { send(Event.LeaveRecipe) }) {
                        Icon(painterResource(R.drawable.ic_arrow_back), stringResource(R.string.back))
                    }
                },
            )
        },
    ) { padding ->
        LazyColumn(Modifier.fillMaxSize().padding(padding)) {
            view.banner?.let { banner -> item { Banner(banner) } }
            if (view.gone) {
                item {
                    Box(Modifier.fillMaxWidth().padding(24.dp), contentAlignment = Alignment.Center) {
                        Button(onClick = { send(Event.LeaveRecipe) }) { Text(stringResource(R.string.back)) }
                    }
                }
                return@LazyColumn
            }
            view.memo?.let { memo ->
                item { Text(memo, modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp)) }
            }
            item {
                Text(
                    stringResource(R.string.units_label),
                    style = MaterialTheme.typography.labelLarge,
                    modifier = Modifier.padding(start = 16.dp, top = 8.dp),
                )
                SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 4.dp)) {
                    UNIT_LABELS.forEachIndexed { index, (units, label) ->
                        SegmentedButton(
                            selected = view.units == units,
                            onClick = { send(Event.SetUnits(units)) },
                            shape = SegmentedButtonDefaults.itemShape(index, UNIT_LABELS.size),
                        ) { Text(stringResource(label), maxLines = 1) }
                    }
                }
            }
            item {
                OutlinedTextField(
                    value = scale,
                    onValueChange = {
                        scale = it
                        send(Event.SetScale(it))
                    },
                    label = { Text(stringResource(R.string.scale_label)) },
                    placeholder = { Text(stringResource(R.string.scale_hint)) },
                    singleLine = true,
                    isError = view.scaleError != null,
                    supportingText = (view.scaleError ?: view.scaleLine)?.let { line ->
                        { Text(line, modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite }) }
                    },
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                    keyboardActions = KeyboardActions(onDone = { focus.clearFocus() }),
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp),
                )
            }
            item {
                Text(
                    stringResource(R.string.ingredients),
                    style = MaterialTheme.typography.titleMedium,
                    modifier = Modifier.padding(start = 16.dp, top = 8.dp, bottom = 4.dp).semantics { heading() },
                )
            }
            if (view.loading) {
                item {
                    val loading = stringResource(R.string.loading)
                    Box(Modifier.fillMaxWidth().padding(24.dp), contentAlignment = Alignment.Center) {
                        CircularProgressIndicator(Modifier.semantics { contentDescription = loading })
                    }
                }
            }
            items(view.ingredients) { ingredient ->
                val converted = stringResource(R.string.converted)
                Row(
                    horizontalArrangement = Arrangement.spacedBy(16.dp),
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 16.dp, vertical = 6.dp)
                        .semantics(mergeDescendants = true) {
                            if (ingredient.converted) stateDescription = converted
                        },
                ) {
                    Text(
                        ingredient.measure,
                        style = MaterialTheme.typography.bodyLarge,
                        // A converted measure is in italics (the view did not save it like that).
                        fontStyle = if (ingredient.converted) FontStyle.Italic else FontStyle.Normal,
                        modifier = Modifier.weight(0.35f),
                    )
                    Text(ingredient.name, style = MaterialTheme.typography.bodyLarge, modifier = Modifier.weight(0.65f))
                }
            }
            if (view.linked.isNotEmpty()) {
                item {
                    Text(
                        stringResource(R.string.linked),
                        style = MaterialTheme.typography.titleMedium,
                        modifier = Modifier.padding(start = 16.dp, top = 16.dp, bottom = 4.dp).semantics { heading() },
                    )
                }
                items(view.linked, key = { it.id }) { linked ->
                    ListItem(
                        headlineContent = { Text(linked.name) },
                        modifier = Modifier.clickable { send(Event.OpenRecipe(linked.id)) },
                    )
                    HorizontalDivider()
                }
            }
            item {
                KeepAwakeRow(view.keepAwake) { send(Event.SetKeepAwake(it)) }
            }
        }
    }
}

@Composable
fun KeepAwakeRow(on: Boolean, set: (Boolean) -> Unit) {
    ListItem(
        headlineContent = { Text(stringResource(R.string.keep_awake)) },
        trailingContent = { Switch(checked = on, onCheckedChange = null) },
        // One switch for TalkBack: the row is the control.
        modifier = Modifier.toggleable(value = on, role = Role.Switch, onValueChange = set),
    )
}
