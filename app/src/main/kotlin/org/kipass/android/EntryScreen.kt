package org.kipass.android

import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.ListItem
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.DropdownMenu
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.widget.Toast
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.CreateDocument
import androidx.compose.foundation.clickable
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.TextButton
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.core.net.toUri
import java.text.DateFormat
import java.util.Date
import kotlinx.coroutines.delay

fun copySecret(context: Context, value: String) {
    Clipboard.copy(context, value, secret = true)
    Toast.makeText(context, R.string.copied_password, Toast.LENGTH_SHORT).show()
}

@Composable
fun EntryScreen(model: AppModel, entry: Entry, onBack: () -> Unit) {
    val details = remember(entry) { Native.entry(entry.id)?.let(::parseDetails) } ?: return
    val context = LocalContext.current
    val field = { key: String -> details.fields.find { it.key == key && !it.empty } }
    // The secret and settings of one-time codes are shown as a code, not as text.
    val known = setOf("Title", "UserName", "Password", "URL", "Notes")
    val others = details.fields.filter { f -> !f.empty && f.key !in known && !(details.hasTotp && (f.key == "otp" || f.key.startsWith("TimeOtp-"))) }

    var deleting by remember { mutableStateOf(false) }
    var menu by remember { mutableStateOf(false) }
    var showingHistory by remember { mutableStateOf(false) }
    var restoring by remember { mutableStateOf(false) }
    val history = remember(entry) { Native.history(entry.id)?.let(::parseHistory).orEmpty() }
    val inBin = model.root?.bin?.allEntries().orEmpty().any { it.id == entry.id }
    // The attachment waiting for the place to save it; its data is read only then.
    var saving by remember { mutableStateOf<String?>(null) }
    val saveFile = rememberLauncherForActivityResult(CreateDocument("application/octet-stream")) { uri ->
        val name = saving ?: return@rememberLauncherForActivityResult
        saving = null
        if (uri == null) return@rememberLauncherForActivityResult
        val ok = runCatching { context.contentResolver.openOutputStream(uri, "w")!!.use { it.write(Native.attachment(entry.id, name)!!) } }.isSuccess
        Toast.makeText(context, if (ok) R.string.file_saved else R.string.save_failed, Toast.LENGTH_SHORT).show()
    }
    Column(Modifier.fillMaxSize().safeDrawingPadding()) {
        Row(Modifier.fillMaxWidth().padding(4.dp)) {
            IconButton(onBack) { Icon(painterResource(R.drawable.arrow_back), stringResource(R.string.back)) }
            Spacer(Modifier.weight(1f))
            val home = model.root?.lines()?.map { it.first }?.find { entry in it.entries }
            if (inBin) {
                TextButton({ restoring = true }, enabled = !model.saving) {
                    Icon(painterResource(R.drawable.restore_from_trash), null, Modifier.padding(end = 8.dp))
                    Text(stringResource(R.string.restore))
                }
                IconButton({ deleting = true }, enabled = !model.saving) { Icon(painterResource(R.drawable.delete_forever), stringResource(R.string.delete_forever)) }
            } else {
                if (home != null) IconButton({ model.edit = Edit(entry, home) }) { Icon(painterResource(R.drawable.edit), stringResource(R.string.edit_entry)) }
                IconButton({ deleting = true }, enabled = !model.saving) { Icon(painterResource(R.drawable.delete), stringResource(R.string.delete_entry)) }
                Box {
                    IconButton({ menu = true }) { Icon(painterResource(R.drawable.more_vert), stringResource(R.string.more)) }
                    DropdownMenu(menu, { menu = false }) {
                        DropdownMenuItem(
                            { Text(stringResource(R.string.duplicate)) },
                            { menu = false; model.duplicate(entry) },
                            leadingIcon = { Icon(painterResource(R.drawable.content_copy), null) },
                            enabled = !model.saving,
                        )
                        DropdownMenuItem(
                            { Text(stringResource(R.string.history_count, history.size)) },
                            { menu = false; showingHistory = true },
                            leadingIcon = { Icon(painterResource(R.drawable.history), null) },
                            enabled = history.isNotEmpty(),
                        )
                    }
                }
            }
        }
        if (deleting) AlertDialog(
            { deleting = false },
            { TextButton({ deleting = false; model.deleteEntry(entry) }) { Text(stringResource(if (inBin) R.string.delete_forever else R.string.delete)) } },
            dismissButton = { TextButton({ deleting = false }) { Text(stringResource(R.string.cancel)) } },
            title = { Text(stringResource(if (inBin) R.string.delete_forever_question else R.string.delete_entry_question)) },
            text = { Text(stringResource(if (inBin) R.string.delete_forever_text else R.string.delete_entry_text)) },
        )
        if (restoring) model.root?.let { root -> ChooseGroup(root, R.string.restore_to, { restoring = false }) { g -> restoring = false; model.restoreEntry(entry, g) } }
        if (showingHistory) HistorySheet(history, { showingHistory = false }) { i -> showingHistory = false; model.restoreVersion(entry, i) }
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp)) {
            Column(Modifier.fillMaxWidth().padding(bottom = 20.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                IconBadge(entry.icon, 72.dp, tint(entry.title))
                Text(entry.title.ifEmpty { stringResource(R.string.no_title) }, Modifier.padding(top = 14.dp), style = MaterialTheme.typography.headlineSmall, textAlign = TextAlign.Center)
            }

            Block(
                buildList<@Composable () -> Unit> {
                    field("UserName")?.let { add { Plain(stringResource(R.string.user_name), it.value) } }
                    field("Password")?.let { add { Secret(stringResource(R.string.password), entry.id, "Password") } }
                    if (details.hasTotp) add { OneTimeCode(entry.id) }
                    field("URL")?.let { add { Website(it.value) } }
                },
            )
            if (!inBin) Block(listOf { GroupsLine(model, entry) })
            Block(others.map { f -> { if (f.secret) Secret(f.key, entry.id, f.key) else Plain(f.key, f.value) } })
            Block(
                buildList<@Composable () -> Unit> {
                    field("Notes")?.let { add { Value(stringResource(R.string.notes), it.value) } }
                    // Tags with the name of a group are shown as groups.
                    val tags = details.tags - model.root?.lines().orEmpty().map { it.first.tag }.toSet()
                    if (tags.isNotEmpty()) add { Value(stringResource(R.string.tags), tags.joinToString(", ")) }
                },
            )
            Block(details.attachments.map { name -> {
                Value(stringResource(R.string.attachment), name, selectable = false, onClick = { saving = name; saveFile.launch(name) }) {
                    IconButton({ saving = name; saveFile.launch(name) }, Modifier.padding(end = 4.dp)) { Icon(painterResource(R.drawable.save), stringResource(R.string.save_file)) }
                }
            } })
            val dates = listOfNotNull(
                details.expiry?.let { (if (it < now()) R.string.expired else R.string.expires) to it },
                details.modified?.let { R.string.modified to it },
                details.created?.let { R.string.created to it },
            )
            val format = remember { DateFormat.getDateTimeInstance(DateFormat.MEDIUM, DateFormat.SHORT) }
            Column(Modifier.padding(start = 4.dp, bottom = 24.dp)) {
                for ((label, time) in dates) {
                    Text("${stringResource(label)}: ${format.format(Date(time * 1000))}", color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodySmall)
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun GroupsLine(model: AppModel, entry: Entry) {
    val groups = (model.root ?: return).let { root -> remember(root) { root.groups.flatMap { it.lines() } } }
    val now = groups.map { it.first }.filter { it.has(entry) }
    var choosing by remember { mutableStateOf(false) }
    Value(stringResource(R.string.groups), now.joinToString(", ") { it.name }.ifEmpty { stringResource(R.string.no_groups) }, onClick = { if (!model.saving) choosing = true }) {
        Box(Modifier.padding(end = 4.dp).size(48.dp), contentAlignment = Alignment.Center) {
            if (model.saving) CircularProgressIndicator(Modifier.size(24.dp), strokeWidth = 3.dp)
            else Icon(painterResource(R.drawable.expand_more), null, tint = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
    if (!choosing) return
    var chosen by remember { mutableStateOf(now.toSet()) }
    ModalBottomSheet({ choosing = false }, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        Text(stringResource(R.string.choose_groups), Modifier.padding(start = 24.dp, bottom = 8.dp), style = MaterialTheme.typography.titleLarge)
        LazyColumn(Modifier.weight(1f, fill = false), contentPadding = PaddingValues(horizontal = 12.dp)) {
            items(groups, { (g, _) -> g.id }) { (g, depth) ->
                val on = g in chosen
                Row(
                    Modifier.fillMaxWidth().clip(CircleShape).toggleable(on, role = Role.Checkbox) { chosen = if (it) chosen + g else chosen - g }
                        .heightIn(min = 56.dp).padding(start = 12.dp + 20.dp * minOf(depth, 5), end = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    IconBadge(g.icon, 36.dp, tint(g.name))
                    Text(g.name, Modifier.weight(1f).padding(horizontal = 14.dp), maxLines = 1, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.bodyLarge)
                    Checkbox(on, null)
                }
            }
        }
        Button({
            choosing = false
            // The entry stays where it is if it can; otherwise the first chosen group becomes its place.
            val home = chosen.find { entry in it.entries } ?: groups.map { it.first }.find { it in chosen } ?: model.root
            if (chosen != now.toSet() && home != null) model.setGroups(entry, home, (chosen - home).toList())
        }, Modifier.fillMaxWidth().padding(horizontal = 24.dp, vertical = 12.dp)) { Text(stringResource(R.string.done)) }
    }
}

@Composable
private fun Block(lines: List<@Composable () -> Unit>) {
    if (lines.isEmpty()) return
    Column(Modifier.padding(bottom = 16.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
        lines.forEachIndexed { i, line ->
            Surface(Modifier.fillMaxWidth(), shape = lineShape(i, lines.size), color = MaterialTheme.colorScheme.surfaceBright) { line() }
        }
    }
}

@Composable
private fun Value(label: String, value: String, style: TextStyle = MaterialTheme.typography.bodyLarge, selectable: Boolean = true, onClick: (() -> Unit)? = null, buttons: @Composable () -> Unit = {}) {
    Row(Modifier.then(if (onClick != null) Modifier.clickable(onClick = onClick) else Modifier).heightIn(min = 68.dp), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f).padding(start = 18.dp, top = 12.dp, bottom = 12.dp, end = 8.dp)) {
            Text(label, color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.labelLarge)
            if (selectable && onClick == null) SelectionContainer { Text(value, style = style) } else Text(value, style = style)
        }
        buttons()
    }
}

@Composable
private fun CopyButton(copy: () -> Unit) =
    IconButton(copy, Modifier.padding(end = 4.dp)) { Icon(painterResource(R.drawable.content_copy), stringResource(R.string.copy)) }

@Composable
private fun Plain(label: String, value: String) {
    val context = LocalContext.current
    val copy = { Clipboard.copy(context, value, secret = false) }
    Value(label, value, onClick = copy) { CopyButton(copy) }
}

@Composable
private fun Secret(label: String, entry: String, key: String) {
    val context = LocalContext.current
    var visible by remember { mutableStateOf(false) }
    val copy = { copySecret(context, Native.value(entry, key).orEmpty()) }
    Value(
        label,
        if (visible) Native.value(entry, key).orEmpty() else "••••••••••",
        MaterialTheme.typography.bodyLarge.copy(fontFamily = if (visible) FontFamily.Monospace else null),
        onClick = copy,
    ) {
        IconButton({ visible = !visible }) {
            Icon(
                painterResource(if (visible) R.drawable.visibility_off else R.drawable.visibility),
                stringResource(if (visible) R.string.hide_password else R.string.show_password),
            )
        }
        CopyButton(copy)
    }
}

@Composable
private fun Website(url: String) {
    val context = LocalContext.current
    Value(stringResource(R.string.website), url, onClick = { Clipboard.copy(context, url, secret = false) }) {
        IconButton({
            val address = if ("://" in url) url else "https://$url"
            try {
                context.startActivity(Intent(Intent.ACTION_VIEW, address.toUri()))
            } catch (_: ActivityNotFoundException) {
                Toast.makeText(context, R.string.no_app, Toast.LENGTH_SHORT).show()
            }
        }, Modifier.padding(end = 4.dp)) { Icon(painterResource(R.drawable.open_in_new), stringResource(R.string.open_website)) }
    }
}

@Composable
private fun OneTimeCode(entry: String) {
    val context = LocalContext.current
    val totp by produceState<Totp?>(null, entry) {
        while (true) {
            value = Native.totp(entry, now())?.split(" ")?.let { Totp(it[0], it[1].toInt(), it[2].toInt()) }
            delay(1000 - System.currentTimeMillis() % 1000)
        }
    }
    val t = totp ?: return
    val copy = { copySecret(context, Native.totp(entry, now())?.substringBefore(" ").orEmpty()) }
    val half = (t.code.length + 1) / 2
    Value(stringResource(R.string.one_time_code), t.code.take(half) + " " + t.code.drop(half), MaterialTheme.typography.headlineSmall.copy(color = MaterialTheme.colorScheme.primary), onClick = copy) {
        Box(Modifier.size(40.dp), contentAlignment = Alignment.Center) {
            CircularProgressIndicator({ t.left.toFloat() / t.period }, Modifier.size(32.dp), strokeWidth = 3.dp)
            Text(t.left.toString(), style = MaterialTheme.typography.labelSmall)
        }
        CopyButton(copy)
    }
}

/** One group of the tree, or the whole list ([root]), for an entry from the recycle bin. */
@Composable
private fun ChooseGroup(root: Group, title: Int, close: () -> Unit, choose: (Group) -> Unit) {
    val lines = remember(root) { root.lines() }
    AlertDialog(
        close,
        {},
        dismissButton = { TextButton(close) { Text(stringResource(R.string.cancel)) } },
        title = { Text(stringResource(title)) },
        text = {
            LazyColumn {
                items(lines, { it.first.id }) { (g, depth) ->
                    Row(Modifier.fillMaxWidth().clickable { choose(g) }.heightIn(min = 48.dp).padding(start = 16.dp * minOf(depth, 5)), verticalAlignment = Alignment.CenterVertically) {
                        IconBadge(g.icon, 32.dp, tint(g.name))
                        Text(if (g === root) stringResource(R.string.all_entries) else g.name, Modifier.padding(start = 12.dp), maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                }
            }
        },
    )
}

/** Older versions of the entry; one can be put back after a question. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun HistorySheet(versions: List<Version>, close: () -> Unit, restore: (Int) -> Unit) {
    val format = remember { DateFormat.getDateTimeInstance(DateFormat.MEDIUM, DateFormat.SHORT) }
    val date = { v: Version -> v.modified?.let { format.format(Date(it * 1000)) }.orEmpty() }
    var asking by remember { mutableStateOf<Int?>(null) }
    ModalBottomSheet(close) {
        Text(stringResource(R.string.history), Modifier.padding(horizontal = 24.dp, vertical = 8.dp), style = MaterialTheme.typography.titleLarge)
        LazyColumn(contentPadding = PaddingValues(bottom = 24.dp)) {
            itemsIndexed(versions) { i, v ->
                val password = stringResource(if (v.samePassword) R.string.same_password else R.string.other_password)
                ListItem(
                    { Text(date(v)) },
                    Modifier.clickable { asking = i },
                    supportingContent = { Text(listOf(v.title, v.user, v.url, password).filter { it.isNotEmpty() }.joinToString(" · "), maxLines = 2, overflow = TextOverflow.Ellipsis) },
                    leadingContent = { Icon(painterResource(R.drawable.history), null) },
                )
            }
        }
    }
    asking?.let { i ->
        AlertDialog(
            { asking = null },
            { TextButton({ asking = null; restore(i) }) { Text(stringResource(R.string.restore)) } },
            dismissButton = { TextButton({ asking = null }) { Text(stringResource(R.string.cancel)) } },
            title = { Text(stringResource(R.string.restore_version_question, date(versions[i]))) },
            text = { Text(stringResource(R.string.restore_version_text)) },
        )
    }
}
