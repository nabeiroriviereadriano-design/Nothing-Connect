package io.github.nabeiroriviereadriano.nothingconnect

import android.app.Application
import io.github.nabeiroriviereadriano.nothingconnect.core.Core
import io.github.nabeiroriviereadriano.nothingconnect.core.Notifs

class NcApp : Application() {
    override fun onCreate() {
        super.onCreate()
        io.github.nabeiroriviereadriano.nothingconnect.core.I18n.init(this, io.github.nabeiroriviereadriano.nothingconnect.core.Prefs(this).language)
        Notifs.createChannels(this)
        Core.init(this)
        io.github.nabeiroriviereadriano.nothingconnect.stream.Streams.init(this)
    }
}
