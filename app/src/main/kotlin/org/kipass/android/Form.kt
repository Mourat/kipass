package org.kipass.android

import android.app.assist.AssistStructure
import android.app.assist.AssistStructure.ViewNode
import android.os.Build
import android.text.InputType
import android.view.View
import android.view.autofill.AutofillId

/**
 * Browsers that tell the truth about the address of the page. Any other app could claim to show
 * any site, so for those the user always confirms the entry. Keep in step with res/xml/autofill.xml.
 * shortcut: known by package name only; compare signatures if fake browsers become a concern.
 */
private val BROWSERS = setOf(
    "com.android.chrome", "com.chrome.beta", "com.sec.android.app.sbrowser", "org.mozilla.firefox", "org.mozilla.firefox_beta",
    "org.mozilla.fenix", "org.mozilla.focus", "com.brave.browser", "com.microsoft.emmx", "com.opera.browser", "com.opera.mini.native",
    "com.vivaldi.browser", "com.duckduckgo.mobile.android", "com.yandex.browser", "com.ecosia.android",
)

/** The login form on the screen of another app; [insecure] is a page without https. */
class Form(val app: String, val site: String?, val insecure: Boolean, val user: AutofillId?, val password: AutofillId?) {
    val isBrowser get() = app in BROWSERS

    /** The address is known for certain. Before Android 9 nothing tells http from https. */
    val trusted get() = site == null || (isBrowser && !insecure && Build.VERSION.SDK_INT >= 28)
}

private enum class Kind { PASSWORD, USER, TEXT, OTHER }
private class Input(val id: AutofillId, val kind: Kind, val site: String?, val focused: Boolean)

fun readForm(structure: AssistStructure): Form? {
    val app = structure.activityComponent.packageName
    val inputs = mutableListOf<Input>()
    val sites = mutableSetOf<String>()
    var insecure = false

    fun walk(node: ViewNode, parentSite: String?) {
        val site = node.webDomain?.let(::hostOf)?.also(sites::add) ?: parentSite
        if (Build.VERSION.SDK_INT >= 28 && node.webScheme == "http") insecure = true
        val id = node.autofillId
        if (id != null && node.autofillType == View.AUTOFILL_TYPE_TEXT && node.visibility == View.VISIBLE && node.isEnabled) {
            inputs += Input(id, kindOf(node), site, node.isFocused)
        }
        for (i in 0 until node.childCount) walk(node.getChildAt(i), site)
    }
    for (i in 0 until structure.windowNodeCount) walk(structure.getWindowNodeAt(i).rootViewNode, null)

    val focused = inputs.find { it.focused }
    val password = inputs.filter { it.kind == Kind.PASSWORD }.let { all -> all.find { it.focused } ?: all.find { it.site == focused?.site } ?: all.firstOrNull() }
    val user = if (password == null) {
        focused?.takeIf { it.kind == Kind.USER }
    } else {
        val before = inputs.subList(0, inputs.indexOf(password)).filter { it.site == password.site }
        before.lastOrNull { it.kind == Kind.USER } ?: before.lastOrNull { it.kind == Kind.TEXT }
    }
    val main = password ?: user ?: return null
    // Some browsers give the address apart from the page.
    val site = main.site ?: sites.singleOrNull()
    if (site == null && app in BROWSERS) return null
    return Form(app, site, insecure, user?.id, password?.id)
}

private fun kindOf(node: ViewNode): Kind {
    val html = node.htmlInfo?.attributes.orEmpty().associate { it.first.lowercase() to it.second.orEmpty().lowercase() }
    val hints = (node.autofillHints.orEmpty().toList() + html["autocomplete"].orEmpty().split(" ")).map { it.lowercase() }
    val names = listOf(html["name"], html["id"], html["placeholder"], node.idEntry, node.hint).mapNotNull { it?.lowercase() }
    fun hinted(vararg words: String) = hints.any { h -> words.any { it in h } }
    val type = html["type"]
    return when {
        hinted("new-password", "newpassword", "one-time-code", "otp") || type == "search" || type == "hidden" -> Kind.OTHER
        hinted("password") || type == "password" || isPassword(node.inputType) -> Kind.PASSWORD
        hinted("username", "email", "phone", "tel") || type == "email" || type == "tel" -> Kind.USER
        names.any { n -> listOf("user", "login", "mail", "identifiant", "логин", "почт").any { it in n } } -> Kind.USER
        else -> Kind.TEXT
    }
}

private fun isPassword(inputType: Int): Boolean {
    val variation = inputType and InputType.TYPE_MASK_VARIATION
    return when (inputType and InputType.TYPE_MASK_CLASS) {
        InputType.TYPE_CLASS_TEXT -> variation == InputType.TYPE_TEXT_VARIATION_PASSWORD ||
            variation == InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD || variation == InputType.TYPE_TEXT_VARIATION_WEB_PASSWORD
        InputType.TYPE_CLASS_NUMBER -> variation == InputType.TYPE_NUMBER_VARIATION_PASSWORD
        else -> false
    }
}
