package org.kipass.android

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.unit.dp

/** The entry editor; [entry] is null for a new entry in [group]. */
class Edit(val entry: Entry?, val group: Group)

/** One field as it is saved. */
data class EditField(val key: String, val value: String, val secret: Boolean)

private val STANDARD = listOf("Title", "UserName", "Password", "URL", "Notes")

private class Line(key: String, value: String, secret: Boolean) {
    var key by mutableStateOf(key)
    var value by mutableStateOf(value)
    var secret by mutableStateOf(secret)
    fun saved() = EditField(key.trim(), value, secret)
}

@Composable
fun EditScreen(model: AppModel, edit: Edit) {
    val start = remember(edit) {
        val e = edit.entry
        e?.let { Native.entry(it.id)?.let(::parseDetails) }?.fields.orEmpty()
            .map { EditField(it.key, if (it.secret && e != null) Native.value(e.id, it.key).orEmpty() else it.value, it.secret) }
    }
    val lines = remember(edit) {
        val standard = STANDARD.map { k -> start.find { it.key == k } ?: EditField(k, "", k == "Password") }
        mutableStateListOf(*(standard + start.filter { it.key !in STANDARD }).map { Line(it.key, it.value, it.secret) }.toTypedArray())
    }
    val fields = { lines.map { it.saved() } }
    val unchanged = remember(edit) { fields() }
    var asking by remember { mutableStateOf(false) }
    val close = { if (fields() == unchanged) model.edit = null else asking = true }
    BackHandler(onBack = close)
    val line = { key: String -> lines.first { it.key == key } }
    // Keys of the on-screen keyboard do not count as touches of this app.
    val typed = { l: Line, text: String -> l.value = text; model.onTouched() }

    Column(Modifier.fillMaxSize().safeDrawingPadding().imePadding()) {
        Row(Modifier.fillMaxWidth().padding(4.dp), verticalAlignment = Alignment.CenterVertically) {
            IconButton(close) { Icon(painterResource(R.drawable.close), stringResource(R.string.cancel)) }
            Text(stringResource(if (edit.entry == null) R.string.new_entry else R.string.edit_entry), Modifier.weight(1f).padding(start = 8.dp), style = MaterialTheme.typography.titleLarge)
            Button({ model.saveEntry(edit, fields()) }, Modifier.padding(end = 8.dp), enabled = !model.saving) {
                if (model.saving) CircularProgressIndicator(Modifier.size(20.dp), strokeWidth = 2.dp) else Text(stringResource(R.string.save))
            }
        }
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Input(line("Title"), stringResource(R.string.title), typed)
            Input(line("UserName"), stringResource(R.string.user_name), typed)
            Input(line("Password"), stringResource(R.string.password), typed, KeyboardType.Password, hidden = true)
            TextButton({ typed(line("Password"), Native.generate()) }) {
                Icon(painterResource(R.drawable.password), null, Modifier.padding(end = 8.dp))
                Text(stringResource(R.string.generate_password))
            }
            Input(line("URL"), stringResource(R.string.website), typed, KeyboardType.Uri)
            Input(line("Notes"), stringResource(R.string.notes), typed, single = false)

            Text(stringResource(R.string.more_fields), Modifier.padding(top = 12.dp), style = MaterialTheme.typography.titleMedium)
            for (l in lines.filter { it.key !in STANDARD || it !== line(it.key) }) {
                Surface(shape = MaterialTheme.shapes.large, color = MaterialTheme.colorScheme.surfaceBright) {
                    Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            OutlinedTextField(l.key, { l.key = it; model.onTouched() }, Modifier.weight(1f), label = { Text(stringResource(R.string.field_name)) }, singleLine = true)
                            IconButton({ lines.remove(l) }) { Icon(painterResource(R.drawable.delete), stringResource(R.string.delete_field)) }
                        }
                        Input(l, stringResource(R.string.field_value), typed, if (l.secret) KeyboardType.Password else KeyboardType.Text, hidden = l.secret)
                        Row(Modifier.toggleable(l.secret, role = Role.Checkbox) { l.secret = it }, verticalAlignment = Alignment.CenterVertically) {
                            Checkbox(l.secret, null)
                            Text(stringResource(R.string.hide_value), Modifier.padding(start = 8.dp, end = 8.dp))
                        }
                    }
                }
            }
            OutlinedButton({ lines += Line("", "", false) }, Modifier.padding(bottom = 32.dp)) { Text(stringResource(R.string.add_field)) }
        }
    }

    if (asking) AlertDialog(
        { asking = false },
        { TextButton({ asking = false; model.edit = null }) { Text(stringResource(R.string.discard)) } },
        dismissButton = { TextButton({ asking = false }) { Text(stringResource(R.string.keep_editing)) } },
        title = { Text(stringResource(R.string.discard_changes)) },
    )
}

@Composable
private fun Input(l: Line, label: String, typed: (Line, String) -> Unit, type: KeyboardType = KeyboardType.Text, hidden: Boolean = false, single: Boolean = true) {
    var visible by remember { mutableStateOf(false) }
    OutlinedTextField(
        l.value,
        { typed(l, it) },
        Modifier.fillMaxWidth(),
        label = { Text(label) },
        singleLine = single,
        minLines = if (single) 1 else 3,
        visualTransformation = if (hidden && !visible) PasswordVisualTransformation() else VisualTransformation.None,
        trailingIcon = if (!hidden) null else {
            {
                IconButton({ visible = !visible }) {
                    Icon(
                        painterResource(if (visible) R.drawable.visibility_off else R.drawable.visibility),
                        stringResource(if (visible) R.string.hide_password else R.string.show_password),
                    )
                }
            }
        },
        keyboardOptions = KeyboardOptions(keyboardType = type, autoCorrectEnabled = false),
    )
}
