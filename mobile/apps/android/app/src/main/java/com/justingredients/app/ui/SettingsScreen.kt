package com.justingredients.app.ui

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.justingredients.app.R
import com.justingredients.core.Event
import com.justingredients.core.Lang
import com.justingredients.core.SettingsView

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SettingsScreen(view: SettingsView, send: (Event) -> Unit, back: () -> Unit) {
    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(stringResource(R.string.settings)) },
                navigationIcon = {
                    IconButton(onClick = back) {
                        Icon(painterResource(R.drawable.ic_arrow_back), stringResource(R.string.back))
                    }
                },
            )
        },
    ) { padding ->
        Column(Modifier.fillMaxSize().padding(padding).verticalScroll(rememberScrollState())) {
            Section(stringResource(R.string.lang_label))
            Column(Modifier.selectableGroup()) {
                // `null`: the account's choice (made in the bot), shown with what it is now.
                val account = stringResource(if (view.lang == Lang.FR) R.string.lang_fr else R.string.lang_en)
                Choice("${stringResource(R.string.from_account)} ($account)", view.langFromAccount) {
                    send(Event.SetLang(null))
                }
                Choice(stringResource(R.string.lang_fr), !view.langFromAccount && view.lang == Lang.FR) {
                    send(Event.SetLang(Lang.FR))
                }
                Choice(stringResource(R.string.lang_en), !view.langFromAccount && view.lang == Lang.EN) {
                    send(Event.SetLang(Lang.EN))
                }
            }
            HorizontalDivider()
            Section(stringResource(R.string.default_units_label))
            Column(Modifier.selectableGroup()) {
                val account = UNIT_LABELS.first { it.first == view.units }.second
                Choice("${stringResource(R.string.from_account)} (${stringResource(account)})", view.unitsFromAccount) {
                    send(Event.SetDefaultUnits(null))
                }
                UNIT_LABELS.forEach { (units, label) ->
                    Choice(stringResource(label), !view.unitsFromAccount && view.units == units) {
                        send(Event.SetDefaultUnits(units))
                    }
                }
            }
            HorizontalDivider()
            KeepAwakeRow(view.keepAwake) { send(Event.SetKeepAwake(it)) }
            HorizontalDivider()
            view.message?.let {
                Text(
                    it,
                    color = MaterialTheme.colorScheme.error,
                    modifier = Modifier.padding(Space.m).semantics { liveRegion = LiveRegionMode.Polite },
                )
            }
            TextButton(onClick = { send(Event.SignOut) }, modifier = Modifier.padding(horizontal = Space.s)) {
                Text(stringResource(R.string.sign_out))
            }
            OutlinedButton(
                onClick = { send(Event.AskDeleteAccount) },
                enabled = !view.deleting,
                colors = ButtonDefaults.outlinedButtonColors(contentColor = MaterialTheme.colorScheme.error),
                modifier = Modifier.padding(horizontal = Space.m, vertical = Space.s),
            ) {
                if (view.deleting) CircularProgressIndicator(Modifier.padding(end = Space.s), strokeWidth = 2.dp)
                Text(stringResource(R.string.delete_account))
            }
        }
    }
    if (view.confirmingDelete) {
        AlertDialog(
            onDismissRequest = { send(Event.CancelDeleteAccount) },
            title = { Text(stringResource(R.string.delete_title)) },
            text = { Text(stringResource(R.string.delete_text)) },
            confirmButton = {
                TextButton(
                    onClick = { send(Event.ConfirmDeleteAccount) },
                    colors = ButtonDefaults.textButtonColors(contentColor = MaterialTheme.colorScheme.error),
                ) { Text(stringResource(R.string.delete_confirm)) }
            },
            dismissButton = {
                TextButton(onClick = { send(Event.CancelDeleteAccount) }) { Text(stringResource(R.string.cancel)) }
            },
        )
    }
}

@Composable
private fun Section(title: String) {
    Text(
        title,
        style = MaterialTheme.typography.titleSmall,
        color = MaterialTheme.colorScheme.primary,
        modifier = Modifier.padding(start = Space.m, top = Space.m, bottom = Space.xs).semantics { heading() },
    )
}

@Composable
private fun Choice(label: String, selected: Boolean, pick: () -> Unit) {
    ListItem(
        headlineContent = { Text(label) },
        leadingContent = { RadioButton(selected = selected, onClick = null) },
        modifier = Modifier.fillMaxWidth().selectable(selected = selected, role = Role.RadioButton, onClick = pick),
    )
}
