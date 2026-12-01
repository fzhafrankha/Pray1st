package id.prayerreminder.app

import android.content.Context
import android.net.ConnectivityManager
import android.net.Network

/** Tells the Engine when the default network comes up, so failed schedule fetches retry. */
object Net {
    private var started = false

    @Synchronized
    fun start(ctx: Context) {
        if (started) return
        started = true
        val cm = ctx.getSystemService(ConnectivityManager::class.java)
        // onAvailable runs on ConnectivityManager's thread, never the main thread.
        cm.registerDefaultNetworkCallback(object : ConnectivityManager.NetworkCallback() {
            override fun onAvailable(network: Network) = Native.onNetworkAvailable()
        })
    }
}
