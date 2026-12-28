package dev.makepad.android;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.os.Build;
import android.os.IBinder;

/**
 * Lightweight Android foreground service that keeps Collie's SSH session
 * and forwarded 127.0.0.1 loopback tunnels alive while the user is in Chrome
 * or another app (preventing Android 15 / One UI background socket freezing).
 */
public class CollieKeepAliveService extends Service {
    private static final String CHANNEL_ID = "collie_keepalive";
    private static final int NOTIF_ID = 7002;
    public static final String ACTION_STOP = "org.collie.action.STOP";

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        if (intent != null && ACTION_STOP.equals(intent.getAction())) {
            stopForegroundCompat();
            stopSelf();
            return START_NOT_STICKY;
        }
        ensureChannel();
        Notification notif = buildNotification();
        if (Build.VERSION.SDK_INT >= 29) {
            startForeground(NOTIF_ID, notif, ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC);
        } else {
            startForeground(NOTIF_ID, notif);
        }
        return START_STICKY;
    }

    @Override
    public void onDestroy() {
        stopForegroundCompat();
        super.onDestroy();
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    private void stopForegroundCompat() {
        if (Build.VERSION.SDK_INT >= 24) {
            stopForeground(STOP_FOREGROUND_REMOVE);
        } else {
            stopForeground(true);
        }
    }

    private void ensureChannel() {
        if (Build.VERSION.SDK_INT < 26) {
            return;
        }
        NotificationManager nm = (NotificationManager) getSystemService(NOTIFICATION_SERVICE);
        if (nm == null || nm.getNotificationChannel(CHANNEL_ID) != null) {
            return;
        }
        NotificationChannel ch = new NotificationChannel(
            CHANNEL_ID,
            "Collie SSH",
            NotificationManager.IMPORTANCE_LOW
        );
        ch.setDescription("Keeps active SSH connections and tunnels alive in the background.");
        ch.setShowBadge(false);
        nm.createNotificationChannel(ch);
    }

    private Notification buildNotification() {
        Intent launch = getPackageManager().getLaunchIntentForPackage(getPackageName());
        PendingIntent pi = null;
        if (launch != null) {
            int piFlags = Build.VERSION.SDK_INT >= 23
                ? PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT
                : PendingIntent.FLAG_UPDATE_CURRENT;
            pi = PendingIntent.getActivity(this, 0, launch, piFlags);
        }
        Notification.Builder b = Build.VERSION.SDK_INT >= 26
            ? new Notification.Builder(this, CHANNEL_ID)
            : new Notification.Builder(this);
        int iconId = getResources().getIdentifier("ic_stat_collie", "drawable", getPackageName());
        if (iconId == 0) {
            iconId = android.R.drawable.stat_notify_sync_noanim;
        }
        b.setContentTitle("Collie SSH active")
            .setContentText("Keeping connections and tunnels alive")
            .setSmallIcon(iconId)
            .setOngoing(true);
        if (pi != null) {
            b.setContentIntent(pi);
        }
        return b.build();
    }
}
