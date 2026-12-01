package id.prayerreminder.app

import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import android.os.Handler
import android.os.Looper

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
        scheduleRefresh()
    }

    /** Hourly (config) refresh; also retries fetches that failed while the device stayed online. */
    private fun scheduleRefresh() {
        val period = Native.refreshIntervalMs()
        if (period <= 0) return
        val handler = Handler(Looper.getMainLooper())
        handler.postDelayed(object : Runnable {
            override fun run() {
                Native.refreshSchedules()
                handler.postDelayed(this, period)
            }
        }, period)
    }
}
