package org.kipass.android

import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.draw.clip
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.material3.Text
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.clickable
import org.json.JSONObject
import java.io.ByteArrayOutputStream
import androidx.core.graphics.createBitmap
import androidx.core.content.ContextCompat
import android.util.Base64
import android.graphics.Canvas
import android.graphics.Bitmap
import android.content.Context
import android.graphics.BitmapFactory
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/** Material symbols with the meaning of the 69 standard KeePass icons, in KeePass order. */
internal val standard = intArrayOf(
    R.drawable.key, R.drawable.public_, R.drawable.warning, R.drawable.dns, R.drawable.bookmark, // 0
    R.drawable.forum, R.drawable.extension, R.drawable.article, R.drawable.hub, R.drawable.badge,
    R.drawable.draft, R.drawable.photo_camera, R.drawable.sensors, R.drawable.vpn_key, R.drawable.bolt, // 10
    R.drawable.scanner, R.drawable.travel_explore, R.drawable.album, R.drawable.monitor, R.drawable.mail,
    R.drawable.settings, R.drawable.assignment, R.drawable.note_add, R.drawable.monitor, R.drawable.bolt, // 20
    R.drawable.mark_email_unread, R.drawable.save, R.drawable.hard_drive, R.drawable.help, R.drawable.enhanced_encryption,
    R.drawable.terminal, R.drawable.print, R.drawable.apps, R.drawable.play_arrow, R.drawable.tune, // 30
    R.drawable.computer, R.drawable.inventory_2, R.drawable.account_balance, R.drawable.hard_drive, R.drawable.schedule,
    R.drawable.manage_search, R.drawable.flag, R.drawable.memory, R.drawable.delete, R.drawable.sticky_note_2, // 40
    R.drawable.timer_off, R.drawable.info, R.drawable.package_2, R.drawable.folder, R.drawable.folder_open,
    R.drawable.folder_managed, R.drawable.lock_open, R.drawable.encrypted, R.drawable.check_circle, R.drawable.edit, // 50
    R.drawable.image, R.drawable.menu_book, R.drawable.list, R.drawable.manage_accounts, R.drawable.build,
    R.drawable.home, R.drawable.star, R.drawable.code, R.drawable.draw, R.drawable.smartphone, // 60
    R.drawable.school, R.drawable.payments, R.drawable.workspace_premium, R.drawable.smartphone,
)

/**
 * The KiPass set: icons by meaning for groups and entries, by theme. A database keeps a chosen one as a
 * picture of its own named `kipass:<name>`, so KeePass shows it too; KiPass draws the symbol instead.
 */
internal val kipassIcons = listOf(
    "account_balance" to R.drawable.account_balance,
    "credit_card" to R.drawable.credit_card,
    "payments" to R.drawable.payments,
    "savings" to R.drawable.savings,
    "wallet" to R.drawable.wallet,
    "currency_bitcoin" to R.drawable.currency_bitcoin,
    "receipt_long" to R.drawable.receipt_long,
    "shopping_cart" to R.drawable.shopping_cart,
    "shopping_bag" to R.drawable.shopping_bag,
    "storefront" to R.drawable.storefront,
    "local_shipping" to R.drawable.local_shipping,
    "sell" to R.drawable.sell,
    "mail" to R.drawable.mail,
    "alternate_email" to R.drawable.alternate_email,
    "forum" to R.drawable.forum,
    "chat" to R.drawable.chat,
    "call" to R.drawable.call,
    "group" to R.drawable.group,
    "share" to R.drawable.share,
    "movie" to R.drawable.movie,
    "live_tv" to R.drawable.live_tv,
    "music_note" to R.drawable.music_note,
    "sports_esports" to R.drawable.sports_esports,
    "photo_camera" to R.drawable.photo_camera,
    "menu_book" to R.drawable.menu_book,
    "sports_soccer" to R.drawable.sports_soccer,
    "work" to R.drawable.work,
    "business_center" to R.drawable.business_center,
    "badge" to R.drawable.badge,
    "id_card" to R.drawable.id_card,
    "contract" to R.drawable.contract,
    "description" to R.drawable.description,
    "gavel" to R.drawable.gavel,
    "school" to R.drawable.school,
    "home" to R.drawable.home,
    "family_restroom" to R.drawable.family_restroom,
    "child_care" to R.drawable.child_care,
    "pets" to R.drawable.pets,
    "favorite" to R.drawable.favorite,
    "medical_services" to R.drawable.medical_services,
    "local_pharmacy" to R.drawable.local_pharmacy,
    "fitness_center" to R.drawable.fitness_center,
    "flight" to R.drawable.flight,
    "train" to R.drawable.train,
    "directions_car" to R.drawable.directions_car,
    "local_gas_station" to R.drawable.local_gas_station,
    "hotel" to R.drawable.hotel,
    "luggage" to R.drawable.luggage,
    "map" to R.drawable.map,
    "park" to R.drawable.park,
    "restaurant" to R.drawable.restaurant,
    "local_cafe" to R.drawable.local_cafe,
    "bolt" to R.drawable.bolt,
    "water_drop" to R.drawable.water_drop,
    "construction" to R.drawable.construction,
    "computer" to R.drawable.computer,
    "smartphone" to R.drawable.smartphone,
    "tv" to R.drawable.tv,
    "devices" to R.drawable.devices,
    "print" to R.drawable.print,
    "router" to R.drawable.router,
    "wifi" to R.drawable.wifi,
    "cloud" to R.drawable.cloud,
    "storage" to R.drawable.storage,
    "dns" to R.drawable.dns,
    "terminal" to R.drawable.terminal,
    "code" to R.drawable.code,
    "key" to R.drawable.key,
    "vpn_key" to R.drawable.vpn_key,
    "lock" to R.drawable.lock,
    "security" to R.drawable.security,
    "public" to R.drawable.public_,
    "language" to R.drawable.language,
    "rocket_launch" to R.drawable.rocket_launch,
    "star" to R.drawable.star,
)

/** Names of KiPass icons that fit [text], best first. */
fun suggestedIcons(text: String): List<String> = if (text.isBlank()) emptyList() else Native.suggestIcons(text).orEmpty().lines().filter { it.isNotEmpty() }

private fun ownIcon(name: String?) = kipassIcons.find { it.first == name }?.second

/** JSON for the core: the icon [ref], with the picture KeePass shows when it is one of the KiPass set. */
fun iconJson(context: Context, ref: IconRef): JSONObject {
    val json = JSONObject().put("icon", ref.id)
    val res = ownIcon(ref.own) ?: return json.put("custom", JSONObject.NULL)
    val bitmap = createBitmap(64, 64)
    ContextCompat.getDrawable(context, res)!!.mutate().apply { setTint(0xFF3C4043.toInt()); setBounds(4, 4, 60, 60); draw(Canvas(bitmap)) }
    val png = ByteArrayOutputStream().also { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }.toByteArray()
    return json.put("custom", JSONObject().put("name", ref.own).put("png", Base64.encodeToString(png, Base64.NO_WRAP)))
}

/** Picks an icon: the KiPass set first, then the standard icons of KeePass. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun IconPicker(current: IconRef, title: String, close: () -> Unit, pick: (IconRef) -> Unit) = ModalBottomSheet(close, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
    val off = Tint(MaterialTheme.colorScheme.surfaceContainerHigh, MaterialTheme.colorScheme.onSurface)
    @Composable
    fun Choice(ref: IconRef, chosen: Boolean, label: String?) = Box(
        Modifier.padding(6.dp).clip(CircleShape).semantics { if (label != null) contentDescription = label }.clickable { pick(ref); close() },
        contentAlignment = Alignment.Center,
    ) { IconBadge(ref, 52.dp, if (chosen) tint("") else off) }
    val suggested = remember(title) { suggestedIcons(title) }
    LazyVerticalGrid(GridCells.Adaptive(64.dp), contentPadding = PaddingValues(12.dp)) {
        if (suggested.isNotEmpty()) {
            item(span = { GridItemSpan(maxLineSpan) }) { Text(stringResource(R.string.icons_suggested), Modifier.padding(8.dp), style = MaterialTheme.typography.titleMedium) }
            items(suggested.size) { i -> Choice(IconRef(current.id, null, suggested[i]), current.own == suggested[i], suggested[i].replace('_', ' ')) }
        }
        item(span = { GridItemSpan(maxLineSpan) }) { Text(stringResource(R.string.icons_by_meaning), Modifier.padding(8.dp), style = MaterialTheme.typography.titleMedium) }
        items(kipassIcons.size) { i ->
            val name = kipassIcons[i].first
            // The standard number stays for programs that do not show pictures.
            Choice(IconRef(current.id, null, name), current.own == name, name.replace('_', ' '))
        }
        item(span = { GridItemSpan(maxLineSpan) }) { Text(stringResource(R.string.icons_keepass), Modifier.padding(8.dp), style = MaterialTheme.typography.titleMedium) }
        items(standard.size) { i -> Choice(IconRef(i, null), current.custom == null && current.own == null && current.id == i, null) }
    }
}

/** The icon in a round tonal badge; pictures added by the user are shown as they are. */
@Composable
fun IconBadge(icon: IconRef, size: Dp = 40.dp, tint: Tint = Tint(MaterialTheme.colorScheme.primaryContainer, MaterialTheme.colorScheme.onPrimaryContainer)) {
    val symbol = ownIcon(icon.own)
    val own = remember(icon) {
        if (symbol != null) null else icon.custom?.let(Native::icon)?.let { BitmapFactory.decodeByteArray(it, 0, it.size) }?.asImageBitmap()
    }
    Surface(Modifier.size(size), shape = CircleShape, color = tint.container, contentColor = tint.icon) {
        Box(contentAlignment = Alignment.Center) {
            if (own != null) {
                Image(own, null, Modifier.size(size * 0.6f))
            } else {
                Icon(painterResource(symbol ?: standard.getOrElse(icon.id) { R.drawable.key }), null, Modifier.size(size * 0.55f))
            }
        }
    }
}
