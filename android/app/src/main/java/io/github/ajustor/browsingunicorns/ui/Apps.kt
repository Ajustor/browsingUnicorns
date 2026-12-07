package io.github.ajustor.browsingunicorns.ui

import androidx.compose.foundation.Image
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Home
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.addPathNodes
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.ajustor.browsingunicorns.BrowserController
import io.github.ajustor.browsingunicorns.R
import io.github.ajustor.browsingunicorns.WebAppShortcuts
import uniffi.mobile.WebAppInfo

/** A phone with an arrow coming down into it: install as an app. */
val InstallAppIcon: ImageVector = ImageVector.Builder(
    name = "InstallApp",
    defaultWidth = 24.dp,
    defaultHeight = 24.dp,
    viewportWidth = 24f,
    viewportHeight = 24f,
).addPath(
    pathData = addPathNodes(
        "M18,1.01L8,1c-1.1,0 -2,0.9 -2,2v3h2V5h10v14H8v-1H6v3c0,1.1 0.9,2 2,2h10c1.1,0 2,-0.9 2,-2V3" +
            "c0,-1.1 -0.9,-1.99 -2,-1.99zM10,15h2V8H5v2h3.59L3,15.59 4.41,17 10,11.41V15z",
    ),
    fill = SolidColor(Color.Black),
).build()

/** The shown page offers to be installed: the cyan button of the address bar. */
@Composable
fun InstallAppButton(c: BrowserController) {
    val offer = c.appOffer ?: return
    if (!offer.pwa || offer.installed) return
    IconButton(onClick = { c.offerInstall() }) {
        Icon(InstallAppIcon, contentDescription = stringResource(R.string.install_pwa), tint = Unicorn.Cyan)
    }
}

/** Installing the shown page: its name (editable), what it does. */
@Composable
fun InstallAppDialog(c: BrowserController) {
    val offer = c.installingApp ?: return
    var name by remember(offer) { mutableStateOf(offer.name) }
    AlertDialog(
        onDismissRequest = { if (!c.appBusy) c.installingApp = null },
        icon = { Icon(InstallAppIcon, contentDescription = null) },
        title = { Text(stringResource(R.string.install_app_title)) },
        text = {
            Column {
                OutlinedTextField(
                    value = name,
                    onValueChange = { name = it },
                    label = { Text(stringResource(R.string.app_name_label)) },
                    singleLine = true,
                    enabled = !c.appBusy,
                    modifier = Modifier.fillMaxWidth(),
                )
                Spacer(Modifier.height(12.dp))
                if (offer.pwa) {
                    Text(stringResource(R.string.app_made_to_be_installed), style = MaterialTheme.typography.bodyMedium)
                    Spacer(Modifier.height(6.dp))
                }
                Text(stringResource(R.string.install_app_explained), style = MaterialTheme.typography.bodySmall)
            }
        },
        confirmButton = {
            if (c.appBusy) {
                CircularProgressIndicator(Modifier.size(24.dp))
            } else {
                TextButton(onClick = { c.installApp(name) }, enabled = name.isNotBlank()) {
                    Text(stringResource(R.string.install))
                }
            }
        },
        dismissButton = {
            TextButton(onClick = { c.installingApp = null }, enabled = !c.appBusy) {
                Text(stringResource(R.string.cancel))
            }
        },
    )
}

/** The installed apps: open one, put it on the home screen again, uninstall it. */
@Composable
fun AppsScreen(c: BrowserController) {
    var removing by remember { mutableStateOf<WebAppInfo?>(null) }
    removing?.let { app ->
        AlertDialog(
            onDismissRequest = { removing = null },
            title = { Text(app.name) },
            text = { Text(stringResource(R.string.app_uninstall_confirm)) },
            confirmButton = {
                TextButton(onClick = {
                    c.uninstallApp(app)
                    removing = null
                }) { Text(stringResource(R.string.uninstall)) }
            },
            dismissButton = { TextButton(onClick = { removing = null }) { Text(stringResource(R.string.cancel)) } },
        )
    }
    Column(Modifier.fillMaxSize()) {
        Header(c, stringResource(R.string.apps))
        if (c.webApps.isEmpty()) {
            Text(
                stringResource(R.string.apps_empty),
                style = MaterialTheme.typography.bodyMedium,
                modifier = Modifier.padding(20.dp),
            )
        }
        LazyColumn {
            items(c.webApps, key = { it.id }) { app ->
                AppRow(app, onOpen = { c.openApp(app) }, onPin = { c.pinApp(app) }, onRemove = { removing = app })
            }
        }
    }
}

@Composable
private fun AppRow(app: WebAppInfo, onOpen: () -> Unit, onPin: () -> Unit, onRemove: () -> Unit) {
    val context = LocalContext.current
    val icon = remember(app) { WebAppShortcuts.icon(context, app).asImageBitmap() }
    Surface(
        color = MaterialTheme.colorScheme.surfaceVariant,
        shape = RoundedCornerShape(12.dp),
        modifier = Modifier.fillMaxWidth().padding(horizontal = 8.dp, vertical = 3.dp),
    ) {
        Row(
            Modifier.fillMaxWidth().clickable(onClick = onOpen).padding(start = 12.dp, top = 6.dp, bottom = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Image(icon, contentDescription = null, modifier = Modifier.size(36.dp).clip(RoundedCornerShape(8.dp)))
            Column(Modifier.weight(1f).padding(horizontal = 12.dp)) {
                Text(app.name, style = MaterialTheme.typography.bodyLarge, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(
                    app.startUrl,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            IconButton(onClick = onPin) {
                Icon(Icons.Filled.Home, contentDescription = stringResource(R.string.app_add_to_home))
            }
            IconButton(onClick = onRemove) {
                Icon(Icons.Filled.Delete, contentDescription = stringResource(R.string.uninstall))
            }
        }
    }
}
