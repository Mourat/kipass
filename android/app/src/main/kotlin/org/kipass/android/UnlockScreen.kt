package org.kipass.android

import androidx.activity.result.contract.ActivityResultContracts.CreateDocument
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.OpenDocument
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.material3.Surface
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.InputChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp

/** First start (no database chosen yet) and the master password. */
@Composable
fun UnlockScreen(model: AppModel) {
    // Any file type: storages do not know .kdbx.
    val pickDatabase = rememberLauncherForActivityResult(OpenDocument()) { it?.let(model::choose) }
    val pickKeyFile = rememberLauncherForActivityResult(OpenDocument()) { it?.let(model::chooseKeyFile) }
    val any = arrayOf("*/*")
    var creating by remember { mutableStateOf(false) }
    var newBase by remember { mutableStateOf<Pair<String, String>?>(null) }
    val createFile = rememberLauncherForActivityResult(CreateDocument("application/octet-stream")) { uri ->
        val (n, p) = newBase ?: return@rememberLauncherForActivityResult
        newBase = null
        if (uri != null) model.create(uri, n, p)
    }
    val createAgentsFile = rememberLauncherForActivityResult(CreateDocument("application/octet-stream")) { it?.let(model::createAgents) }
    val agentsFile = stringResource(R.string.agents_file)
    if (creating) NewPasswordDialog(model, R.string.new_database, R.string.new_database_text, true, { creating = false }) { n, p ->
        newBase = n to p
        createFile.launch("$n.kdbx")
    }

    Column(
        Modifier.fillMaxSize().safeDrawingPadding().verticalScroll(rememberScrollState()).padding(24.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        val name = model.databaseName
        IconBadge(IconRef(if (name == null) 0 else 52, null), 88.dp)
        Spacer(Modifier.height(20.dp))
        Text(name ?: stringResource(R.string.app_name), style = MaterialTheme.typography.headlineMedium, textAlign = TextAlign.Center)
        if (name == null) {
            Text(
                stringResource(R.string.welcome_text),
                Modifier.padding(vertical = 16.dp).widthIn(max = 420.dp),
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                textAlign = TextAlign.Center,
            )
            Spacer(Modifier.height(8.dp))
            Button({ pickDatabase.launch(any) }, Modifier.height(56.dp)) { Text(stringResource(R.string.choose_database)) }
            TextButton({ creating = true }, Modifier.padding(top = 8.dp)) { Text(stringResource(R.string.new_database)) }
            TextButton({ createAgentsFile.launch(agentsFile) }) { Text(stringResource(R.string.create_agents)) }
            return@Column
        }

        var password by remember(model.current?.id) { mutableStateOf("") }
        var visible by remember { mutableStateOf(false) }
        val focus = remember { FocusRequester() }
        val open = { model.open(password) }
        if (model.dbs.size > 1) DatabaseChoice(model)
        Spacer(Modifier.height(28.dp))
        OutlinedTextField(
            password,
            { password = it; model.error = null },
            Modifier.fillMaxWidth().widthIn(max = 420.dp).focusRequester(focus),
            // Not disabled: that would close the keyboard, and after a wrong password it is needed again.
            readOnly = model.busy,
            label = { Text(stringResource(R.string.master_password)) },
            singleLine = true,
            isError = model.error != null,
            supportingText = model.error?.let { { Text(stringResource(it)) } },
            visualTransformation = if (visible) VisualTransformation.None else PasswordVisualTransformation(),
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password, imeAction = ImeAction.Go),
            keyboardActions = KeyboardActions(onGo = { open() }),
            shape = MaterialTheme.shapes.large,
            trailingIcon = {
                IconButton({ visible = !visible }) {
                    Icon(
                        painterResource(if (visible) R.drawable.visibility_off else R.drawable.visibility),
                        stringResource(if (visible) R.string.hide_password else R.string.show_password),
                    )
                }
            },
        )
        LaunchedEffect(model.current?.id) { focus.requestFocus() }

        val keyFile = model.keyFileName
        if (keyFile == null) {
            TextButton({ pickKeyFile.launch(any) }, enabled = !model.busy) { Text(stringResource(R.string.add_key_file)) }
        } else {
            InputChip(
                true,
                { pickKeyFile.launch(any) },
                { Text(keyFile) },
                leadingIcon = { Icon(painterResource(R.drawable.key), stringResource(R.string.key_file), Modifier.size(20.dp)) },
                trailingIcon = {
                    IconButton({ model.chooseKeyFile(null) }, Modifier.size(24.dp)) {
                        Icon(painterResource(R.drawable.close), stringResource(R.string.remove_key_file), Modifier.size(18.dp))
                    }
                },
            )
        }
        Spacer(Modifier.height(16.dp))
        Button(open, Modifier.fillMaxWidth().widthIn(max = 420.dp).height(56.dp), enabled = !model.busy && (password.isNotEmpty() || keyFile != null)) {
            if (model.busy) CircularProgressIndicator(Modifier.size(24.dp), strokeWidth = 3.dp) else Text(stringResource(R.string.open))
        }
        Spacer(Modifier.height(4.dp))
        if (model.pinSet) {
            val back = { model.error = null; model.usePassword = false }
            BackHandler(onBack = back)
            TextButton(back, enabled = !model.busy) { Text(stringResource(R.string.use_pin)) }
        }
        TextButton({ pickDatabase.launch(any) }, enabled = !model.busy) { Text(stringResource(R.string.other_database)) }
        TextButton({ creating = true }, enabled = !model.busy) { Text(stringResource(R.string.new_database)) }
        TextButton({ createAgentsFile.launch(agentsFile) }, enabled = !model.busy) { Text(stringResource(R.string.create_agents)) }
        // Another database is open: back to it.
        model.openDbs.firstOrNull()?.let { open ->
            BackHandler { model.select(open) }
            TextButton({ model.select(open) }) { Text(stringResource(R.string.cancel)) }
        }
    }
}

/** "name" or "name (for agents)". */
@Composable
fun Db.label() = if (agents) "${name} (${stringResource(R.string.for_agents)})" else name

/** The databases to choose from; the one that waits for its password is marked. */
@Composable
private fun DatabaseChoice(model: AppModel) {
    Column(Modifier.padding(top = 20.dp).fillMaxWidth().widthIn(max = 420.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
        model.dbs.forEachIndexed { i, db ->
            val chosen = db === model.current
            Surface(Modifier.fillMaxWidth(), shape = lineShape(i, model.dbs.size), color = if (chosen) MaterialTheme.colorScheme.primaryContainer else MaterialTheme.colorScheme.surfaceBright) {
                Row(Modifier.clickable(enabled = !model.busy) { model.select(db) }.heightIn(min = 52.dp).padding(horizontal = 16.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text(db.label(), Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
                    if (db.root != null) Icon(painterResource(R.drawable.lock_open), null, Modifier.size(20.dp))
                }
            }
        }
    }
}
