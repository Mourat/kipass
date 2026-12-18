package org.kipass.android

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

/** The icon in a round tonal badge; pictures added by the user are shown as they are. */
@Composable
fun IconBadge(icon: IconRef, size: Dp = 40.dp, tint: Tint = Tint(MaterialTheme.colorScheme.primaryContainer, MaterialTheme.colorScheme.onPrimaryContainer)) {
    val own = remember(icon) {
        icon.custom?.let(Native::icon)?.let { BitmapFactory.decodeByteArray(it, 0, it.size) }?.asImageBitmap()
    }
    Surface(Modifier.size(size), shape = CircleShape, color = tint.container, contentColor = tint.icon) {
        Box(contentAlignment = Alignment.Center) {
            if (own != null) {
                Image(own, null, Modifier.size(size * 0.6f))
            } else {
                Icon(painterResource(standard.getOrElse(icon.id) { R.drawable.key }), null, Modifier.size(size * 0.55f))
            }
        }
    }
}
