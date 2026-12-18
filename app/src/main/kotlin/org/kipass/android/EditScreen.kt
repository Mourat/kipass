package org.kipass.android

import android.net.Uri
import android.provider.OpenableColumns
import android.widget.Toast
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.OpenDocument
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DatePicker
import androidx.compose.material3.DatePickerDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberDatePickerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import java.text.DateFormat
import java.util.Date
import java.util.TimeZone
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject

/** The entry editor; [entry] is null for a new entry in [group]. */
class Edit(val entry: Entry?, val group: Group)

/** One field as it is saved. */
data class EditField(val key: String, val value: String, val secret: Boolean)

/** What the editor saves. [attachments] is null when they did not change; a null file keeps the one of that name. */
class EntryChange(val fields: List<EditField>, val icon: Int, val expiry: Long?, val attachments: List<Pair<String, ByteArray?>>?)

private val STANDARD = listOf("Title", "UserName", "Password", "URL", "Notes")
private const val MAX_FILE = 20 shl 20

/** Fields that hold the settings of one-time codes; the editor shows them as one line. */
private fun isOtp(key: String) = key == "otp" || key.startsWith("TimeOtp-")

private class Line(key: String, value: String, secret: Boolean) {
    var key by mutableStateOf(key)
    var value by mutableStateOf(value)
    var secret by mutableStateOf(secret)
    fun saved() = EditField(key.trim(), value, secret)
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun EditScreen(model: AppModel, edit: Edit) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val details = remember(edit) { edit.entry?.let { Native.entry(it.id) }?.let(::parseDetails) }
    val lines = remember(edit) {
        val e = edit.entry
        val start = details?.fields.orEmpty().map { EditField(it.key, if (it.secret && e != null) Native.value(e.id, it.key).orEmpty() else it.value, it.secret) }
        val standard = STANDARD.map { k -> start.find { it.key == k } ?: EditField(k, "", k == "Password") }
        mutableStateListOf(*(standard + start.filter { it.key !in STANDARD }).map { Line(it.key, it.value, it.secret) }.toTypedArray())
    }
    var icon by remember(edit) { mutableStateOf(edit.entry?.icon?.id ?: 0) }
    var expiry by remember(edit) { mutableStateOf(details?.expiry) }
    val files = remember(edit) { mutableStateListOf(*details?.attachments.orEmpty().map { it to null as ByteArray? }.toTypedArray()) }
    val result = {
        val names = files.map { it.first }
        val filesChanged = names != details?.attachments.orEmpty() || files.any { it.second != null }
        EntryChange(lines.map { it.saved() }, icon, expiry, files.toList().takeIf { filesChanged })
    }
    val unchanged = remember(edit) { result().let { Triple(it.fields, it.icon, it.expiry) } }
    var asking by remember { mutableStateOf(false) }
    val close = {
        val now = result()
        if (Triple(now.fields, now.icon, now.expiry) == unchanged && now.attachments == null) model.edit = null else asking = true
    }
    BackHandler(onBack = close)
    val line = { key: String -> lines.first { it.key == key } }
    // Keys of the on-screen keyboard do not count as touches of this app.
    val typed = { l: Line, text: String -> l.value = text; model.onTouched() }
    val setOtp = { text: String ->
        val fields = Native.otpFields(text)?.let(::JSONObject)
        if (fields == null) {
            Toast.makeText(context, R.string.not_a_key, Toast.LENGTH_LONG).show()
        } else {
            lines.removeAll { isOtp(it.key) }
            fields.keys().forEach { k -> lines += Line(k, fields.getString(k), k == "TimeOtp-Secret-Base32") }
        }
    }
    var choosingIcon by remember { mutableStateOf(false) }
    var choosingDate by remember { mutableStateOf(false) }
    var askingKey by remember { mutableStateOf(false) }
    var generating by remember { mutableStateOf(false) }
    val addFile = rememberLauncherForActivityResult(OpenDocument()) { uri ->
        if (uri != null) scope.launch {
            val file = withContext(Dispatchers.IO) { runCatching { read(context, uri) }.getOrNull() }
            when {
                file == null -> Toast.makeText(context, R.string.file_unreadable, Toast.LENGTH_LONG).show()
                file.second.size > MAX_FILE -> Toast.makeText(context, R.string.file_too_big, Toast.LENGTH_LONG).show()
                else -> {
                    val stem = file.first.substringBeforeLast('.')
                    val ext = file.first.removePrefix(stem)
                    var name = file.first
                    var n = 2
                    while (files.any { it.first == name }) name = "$stem (${n++})$ext"
                    files += name to file.second
                }
            }
        }
    }

    Column(Modifier.fillMaxSize().safeDrawingPadding().imePadding()) {
        Row(Modifier.fillMaxWidth().padding(4.dp), verticalAlignment = Alignment.CenterVertically) {
            IconButton(close) { Icon(painterResource(R.drawable.close), stringResource(R.string.cancel)) }
            Text(stringResource(if (edit.entry == null) R.string.new_entry else R.string.edit_entry), Modifier.weight(1f).padding(start = 8.dp), style = MaterialTheme.typography.titleLarge)
            Button({ model.saveEntry(edit, result()) }, Modifier.padding(end = 8.dp), enabled = !model.saving) {
                if (model.saving) CircularProgressIndicator(Modifier.size(20.dp), strokeWidth = 2.dp) else Text(stringResource(R.string.save))
            }
        }
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.clip(CircleShape).clickable { choosingIcon = true }) {
                    IconBadge(if (icon == edit.entry?.icon?.id) edit.entry.icon else IconRef(icon, null), 56.dp, tint(line("Title").value))
                }
                TextButton({ choosingIcon = true }, Modifier.padding(start = 8.dp)) { Text(stringResource(R.string.change_icon)) }
            }
            Input(line("Title"), stringResource(R.string.title), typed)
            Input(line("UserName"), stringResource(R.string.user_name), typed)
            Input(line("Password"), stringResource(R.string.password), typed, KeyboardType.Password, hidden = true)
            if (line("Password").value.isNotEmpty()) Quality(line("Password").value)
            TextButton({ generating = true }) {
                Icon(painterResource(R.drawable.password), null, Modifier.padding(end = 8.dp))
                Text(stringResource(R.string.generate_password))
            }
            Input(line("URL"), stringResource(R.string.website), typed, KeyboardType.Uri)
            Input(line("Notes"), stringResource(R.string.notes), typed, single = false)

            Card {
                Row(Modifier.fillMaxWidth().toggleable(expiry != null, role = Role.Switch) { expiry = if (it) now() + 365L * 24 * 3600 else null }.heightIn(min = 56.dp).padding(horizontal = 16.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text(stringResource(R.string.expiry), Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge)
                    Switch(expiry != null, null)
                }
                expiry?.let { t ->
                    val format = remember { DateFormat.getDateInstance(DateFormat.LONG).apply { timeZone = TimeZone.getTimeZone("UTC") } }
                    TextButton({ choosingDate = true }, Modifier.padding(start = 4.dp, bottom = 4.dp)) { Text(format.format(Date(t * 1000))) }
                }
            }

            Heading(R.string.one_time_codes)
            Card {
                if (lines.any { isOtp(it.key) }) {
                    Row(Modifier.fillMaxWidth().padding(start = 16.dp, end = 4.dp).heightIn(min = 56.dp), verticalAlignment = Alignment.CenterVertically) {
                        Text(stringResource(R.string.codes_set), Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge)
                        TextButton({ lines.removeAll { isOtp(it.key) } }) { Text(stringResource(R.string.remove)) }
                    }
                } else {
                    Text(stringResource(R.string.codes_text), Modifier.padding(16.dp), color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)
                    Row(Modifier.padding(start = 12.dp, end = 12.dp, bottom = 12.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OutlinedButton({ scanQr(context, setOtp) }) { Text(stringResource(R.string.scan_qr)) }
                        OutlinedButton({ askingKey = true }) { Text(stringResource(R.string.enter_key)) }
                    }
                }
            }

            Heading(R.string.attachments)
            for (f in files) Card {
                Row(Modifier.fillMaxWidth().padding(start = 16.dp).heightIn(min = 56.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text(f.first, Modifier.weight(1f), maxLines = 2, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.bodyLarge)
                    IconButton({ files.remove(f) }) { Icon(painterResource(R.drawable.delete), stringResource(R.string.remove)) }
                }
            }
            OutlinedButton({ addFile.launch(arrayOf("*/*")) }) { Text(stringResource(R.string.add_file)) }

            Heading(R.string.more_fields)
            for (l in lines.filter { (it.key !in STANDARD || it !== line(it.key)) && !isOtp(it.key) }) Card {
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
            OutlinedButton({ lines += Line("", "", false) }, Modifier.padding(bottom = 32.dp)) { Text(stringResource(R.string.add_field)) }
        }
    }

    if (asking) AlertDialog(
        { asking = false },
        { TextButton({ asking = false; model.edit = null }) { Text(stringResource(R.string.discard)) } },
        dismissButton = { TextButton({ asking = false }) { Text(stringResource(R.string.keep_editing)) } },
        title = { Text(stringResource(R.string.discard_changes)) },
    )
    if (generating) GeneratorSheet(model, { typed(line("Password"), it) }) { generating = false }
    if (choosingIcon) ModalBottomSheet({ choosingIcon = false }) {
        LazyVerticalGrid(GridCells.Adaptive(64.dp), contentPadding = PaddingValues(12.dp)) {
            items(standard.size) { i ->
                Box(Modifier.padding(6.dp).clip(CircleShape).clickable { icon = i; choosingIcon = false }, contentAlignment = Alignment.Center) {
                    IconBadge(IconRef(i, null), 52.dp, if (i == icon) tint("") else Tint(MaterialTheme.colorScheme.surfaceContainerHigh, MaterialTheme.colorScheme.onSurface))
                }
            }
        }
    }
    if (choosingDate) {
        val state = rememberDatePickerState((expiry ?: now()) * 1000)
        DatePickerDialog(
            { choosingDate = false },
            { TextButton({ state.selectedDateMillis?.let { expiry = it / 1000 }; choosingDate = false }) { Text(stringResource(R.string.done)) } },
            dismissButton = { TextButton({ choosingDate = false }) { Text(stringResource(R.string.cancel)) } },
        ) { DatePicker(state) }
    }
    if (askingKey) {
        var key by remember { mutableStateOf("") }
        AlertDialog(
            { askingKey = false },
            { TextButton({ askingKey = false; setOtp(key) }, enabled = key.isNotBlank()) { Text(stringResource(R.string.done)) } },
            dismissButton = { TextButton({ askingKey = false }) { Text(stringResource(R.string.cancel)) } },
            title = { Text(stringResource(R.string.enter_key)) },
            text = {
                Column {
                    Text(stringResource(R.string.enter_key_text), Modifier.padding(bottom = 12.dp))
                    OutlinedTextField(key, { key = it; model.onTouched() }, singleLine = true, keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password, autoCorrectEnabled = false))
                }
            },
        )
    }
}

/** Name and bytes of a chosen file. */
private fun read(context: android.content.Context, uri: Uri): Pair<String, ByteArray> {
    val r = context.contentResolver
    val name = r.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { if (it.moveToFirst()) it.getString(0) else null } ?: "file"
    val data = r.openInputStream(uri)!!.use { input ->
        // Stops reading just past the limit, so a huge file does not fill the memory.
        val buf = java.io.ByteArrayOutputStream()
        val chunk = ByteArray(64 shl 10)
        while (buf.size() <= MAX_FILE) {
            val n = input.read(chunk)
            if (n < 0) break
            buf.write(chunk, 0, n)
        }
        buf.toByteArray()
    }
    return name to data
}

@Composable
private fun Heading(text: Int) = Text(stringResource(text), Modifier.padding(top = 12.dp), style = MaterialTheme.typography.titleMedium)

@Composable
private fun Card(content: @Composable () -> Unit) =
    Surface(Modifier.fillMaxWidth(), shape = MaterialTheme.shapes.large, color = MaterialTheme.colorScheme.surfaceBright) { Column { content() } }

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
