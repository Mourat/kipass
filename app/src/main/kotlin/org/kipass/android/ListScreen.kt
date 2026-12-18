package org.kipass.android

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.DrawerValue
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalDrawerSheet
import androidx.compose.material3.ModalNavigationDrawer
import androidx.compose.material3.NavigationDrawerItem
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TextField
import androidx.compose.material3.TextFieldDefaults
import androidx.compose.material3.rememberDrawerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.foundation.layout.Box
import androidx.compose.material3.ExtendedFloatingActionButton
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import java.text.DateFormat
import java.util.Date

/** The list is open to choose an entry for another app or a site named [place]. */
class Picker(val place: String, val fitting: List<Entry>, val onPick: (Entry) -> Unit)

/** Search box on top; below it the search results, or the entries of the chosen group. The groups are in a side menu. */
@Composable
fun ListScreen(model: AppModel, root: Group, picker: Picker? = null) {
    val focus = remember { FocusRequester() }
    val keyboard = LocalFocusManager.current
    // The search box gets the focus once after unlocking, not on every return from an entry.
    var focused by rememberSaveable(root.id) { mutableStateOf(false) }
    LaunchedEffect(Unit) {
        if (!focused && picker?.fitting.isNullOrEmpty()) focus.requestFocus()
        focused = true
    }
    val group = model.group
    val searching = model.query.isNotBlank()
    val menu = rememberDrawerState(DrawerValue.Closed)
    val scope = rememberCoroutineScope()
    BackHandler(menu.isOpen || searching || group != null) {
        if (menu.isOpen) scope.launch { menu.close() } else if (searching) model.query = "" else model.group = null
    }
    // The menu can also be pulled out with a finger while the keyboard is open.
    LaunchedEffect(menu.targetValue) { if (menu.targetValue == DrawerValue.Open) keyboard.clearFocus() }

    ModalNavigationDrawer(
        drawerState = menu,
        drawerContent = {
            GroupMenu(model.databaseName.orEmpty(), root, group) {
                model.group = it
                model.query = ""
                scope.launch { menu.close() }
            }
        },
    ) { Surface(color = MaterialTheme.colorScheme.surfaceContainer) { Column(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.safeDrawing)) {
        Row(Modifier.padding(start = 16.dp, end = 4.dp, top = 8.dp, bottom = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            TextField(
                model.query,
                // Keys of the on-screen keyboard do not count as touches of this app.
                { model.query = it; model.onTouched() },
                Modifier.weight(1f).heightIn(min = 56.dp).focusRequester(focus),
                placeholder = { Text(stringResource(R.string.search)) },
                singleLine = true,
                shape = CircleShape,
                leadingIcon = { IconButton({ scope.launch { menu.open() } }) { Icon(painterResource(R.drawable.menu), stringResource(R.string.groups)) } },
                trailingIcon = if (model.query.isEmpty()) null else {
                    { IconButton({ model.query = "" }) { Icon(painterResource(R.drawable.close), stringResource(R.string.clear)) } }
                },
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search, autoCorrectEnabled = false),
                colors = TextFieldDefaults.colors(
                    focusedContainerColor = MaterialTheme.colorScheme.surfaceContainerHighest,
                    unfocusedContainerColor = MaterialTheme.colorScheme.surfaceContainerHighest,
                    focusedIndicatorColor = Color.Transparent,
                    unfocusedIndicatorColor = Color.Transparent,
                ),
            )
            if (picker == null) IconButton({ keyboard.clearFocus(); model.settingsOpen = true }) { Icon(painterResource(R.drawable.settings), stringResource(R.string.settings)) }
            IconButton(model::lock) { Icon(painterResource(R.drawable.lock), stringResource(R.string.lock)) }
        }
        if (picker == null) UpdateNotice(model.updater)
        model.staleSince?.let {
            val date = DateFormat.getDateTimeInstance(DateFormat.MEDIUM, DateFormat.SHORT).format(Date(it))
            Surface(Modifier.padding(horizontal = 16.dp, vertical = 4.dp).fillMaxWidth(), shape = MaterialTheme.shapes.large, color = MaterialTheme.colorScheme.tertiaryContainer) {
                Text(stringResource(R.string.saved_copy, date), Modifier.padding(16.dp), style = MaterialTheme.typography.bodyMedium)
            }
        }

        val openEntry = picker?.onPick ?: { e: Entry -> keyboard.clearFocus(); model.entry = e }
        // A new list starts from the top, but the place is kept after a visit to an entry.
        val place = if (searching) "?" + model.query else group?.id.orEmpty()
        val state = rememberSaveable(place, saver = LazyListState.Saver) { LazyListState() }
        Box(Modifier.fillMaxSize()) {
        LazyColumn(Modifier.fillMaxSize(), state, PaddingValues(start = 16.dp, end = 16.dp, bottom = if (picker == null) 96.dp else 24.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            if (searching) {
                val found = model.found()
                if (found.isEmpty()) message(R.string.nothing_found)
                entries(found, openEntry, picker == null)
            } else {
                if (picker != null && group == null) {
                    item { Text(stringResource(if (picker.fitting.isEmpty()) R.string.fill_choose else R.string.fill_for, picker.place), Modifier.padding(start = 4.dp, top = 8.dp, bottom = 8.dp), style = MaterialTheme.typography.titleMedium) }
                    entries(picker.fitting, openEntry, copy = false, key = "fitting")
                }
                item {
                    Row(Modifier.heightIn(min = 48.dp), verticalAlignment = Alignment.CenterVertically) {
                        Text(group?.name ?: stringResource(R.string.all_entries), Modifier.weight(1f).padding(start = 4.dp), style = MaterialTheme.typography.titleLarge, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        if (group != null) IconButton({ model.group = null }) { Icon(painterResource(R.drawable.close), stringResource(R.string.all_entries)) }
                    }
                }
                val shown = (group ?: root).sorted
                if (shown.isEmpty()) message(R.string.empty_group)
                entries(shown, openEntry, picker == null)
            }
        }
        if (picker == null) ExtendedFloatingActionButton(
            { Text(stringResource(R.string.new_entry)) },
            { Icon(painterResource(R.drawable.note_add), null) },
            { keyboard.clearFocus(); model.edit = Edit(null, group ?: root) },
            Modifier.align(Alignment.BottomEnd).padding(16.dp),
        )
        }
    } } }
}

/** The tree of groups, all levels open. */
@Composable
private fun GroupMenu(title: String, root: Group, chosen: Group?, choose: (Group?) -> Unit) = ModalDrawerSheet {
    val lines = remember(root) { root.groups.flatMap { it.lines() } }
    LazyColumn(contentPadding = PaddingValues(12.dp)) {
        item { Text(title, Modifier.padding(16.dp), style = MaterialTheme.typography.titleMedium, maxLines = 1, overflow = TextOverflow.Ellipsis) }
        item { MenuLine(IconRef(57, null), stringResource(R.string.all_entries), root.sorted.size, 0, chosen == null) { choose(null) } }
        items(lines, { (g, _) -> g.id }) { (g, depth) -> MenuLine(g.icon, g.name, g.sorted.size, depth, g == chosen) { choose(g) } }
    }
}

@Composable
private fun MenuLine(icon: IconRef, name: String, count: Int, depth: Int, chosen: Boolean, onClick: () -> Unit) = NavigationDrawerItem(
    label = { Text(name, maxLines = 1, overflow = TextOverflow.Ellipsis) },
    selected = chosen,
    onClick = onClick,
    modifier = Modifier.padding(start = 20.dp * minOf(depth, 5)),
    icon = { IconBadge(icon, 36.dp, tint(name)) },
    badge = { Text(count.toString()) },
)

private fun LazyListScope.entries(list: List<Entry>, open: (Entry) -> Unit, copy: Boolean, key: String = "") = itemsIndexed(list, { _, e -> key + e.id }) { i, e ->
    val context = LocalContext.current
    val expired = e.expiry != null && e.expiry < now()
    val subtitle = listOfNotNull(stringResource(R.string.expired).takeIf { expired }, e.user.ifEmpty { e.url }.ifEmpty { null }).joinToString(" · ")
    Line(i, list.size, e.icon, e.title.ifEmpty { stringResource(R.string.no_title) }, subtitle, { open(e) }) {
        if (copy) IconButton({ copySecret(context, Native.value(e.id, "Password").orEmpty()) }, Modifier.padding(end = 4.dp)) {
            Icon(painterResource(R.drawable.content_copy), stringResource(R.string.copy_password), tint = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}

private fun LazyListScope.message(text: Int) = item {
    Text(stringResource(text), Modifier.fillMaxWidth().padding(48.dp), color = MaterialTheme.colorScheme.onSurfaceVariant, textAlign = TextAlign.Center)
}

/** Corners of line [i] of [count] in a block of lines, as in the Android settings. */
fun lineShape(i: Int, count: Int): RoundedCornerShape {
    val top = if (i == 0) 20.dp else 4.dp
    val bottom = if (i == count - 1) 20.dp else 4.dp
    return RoundedCornerShape(top, top, bottom, bottom)
}

@Composable
private fun Line(i: Int, count: Int, icon: IconRef, title: String, subtitle: String?, onClick: () -> Unit, trailing: @Composable () -> Unit) {
    Surface(Modifier.fillMaxWidth(), shape = lineShape(i, count), color = MaterialTheme.colorScheme.surfaceBright) {
        Row(Modifier.clickable(onClick = onClick).heightIn(min = 68.dp).padding(start = 14.dp), verticalAlignment = Alignment.CenterVertically) {
            IconBadge(icon, tint = tint(title))
            Column(Modifier.weight(1f).padding(horizontal = 14.dp, vertical = 10.dp)) {
                Text(title, maxLines = 1, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.bodyLarge)
                if (!subtitle.isNullOrEmpty()) {
                    Text(subtitle, maxLines = 1, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
            trailing()
        }
    }
}

@Composable
private fun UpdateNotice(updater: Updater) {
    val version = updater.version ?: return
    Surface(Modifier.padding(horizontal = 16.dp, vertical = 4.dp).fillMaxWidth(), shape = MaterialTheme.shapes.large, color = MaterialTheme.colorScheme.primaryContainer) {
        Column {
            Row(Modifier.padding(start = 16.dp, end = 8.dp).heightIn(min = 56.dp), verticalAlignment = Alignment.CenterVertically) {
                val text = when (updater.state) {
                    Updater.State.LOADING -> R.string.downloading
                    Updater.State.INSTALLING -> R.string.installing
                    Updater.State.FAILED -> R.string.update_failed
                    else -> R.string.new_version
                }
                Text(stringResource(text, version), Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium)
                if (updater.state != Updater.State.LOADING) TextButton(updater::install) { Text(stringResource(R.string.update)) }
            }
            if (updater.state == Updater.State.LOADING) LinearProgressIndicator({ updater.progress }, Modifier.fillMaxWidth())
        }
    }
}
