/*
 * Catroid: An on-device visual programming system for Android devices
 * Copyright (C) 2010-2026 The Catrobat Team
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU Affero General Public License as
 * published by the Free Software Foundation, either version 3 of the
 * License, or (at your option) any later version.
 */
package org.catrobat.catroid.rust;

import android.util.Log;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.Closeable;
import java.io.IOException;

/** Uma sessão persistente do scheduler Rust, avançada um frame por chamada. */
public final class RustRuntimeSession implements Closeable {
	private static final String TAG = "RustRuntimeSession";
	private long handle;
	private JSONArray pendingInputs = new JSONArray();
	private JSONObject lastSnapshot;

	private RustRuntimeSession(long handle) {
		this.handle = handle;
	}

	public static RustRuntimeSession create(String projectPath, String scene) {
		if (!RustroidBridge.isAvailable()) {
			return null;
		}
		try {
			JSONObject result = new JSONObject(RustroidBridge.createRuntime(projectPath, scene));
			if (!"ok".equals(result.optString("status"))) {
				Log.e(TAG, "RUST_RUNTIME_FALLBACK " + result.optString("error"));
				return null;
			}
			return new RustRuntimeSession(result.getLong("handle"));
		} catch (JSONException exception) {
			Log.e(TAG, "RUST_RUNTIME_FALLBACK invalid create response", exception);
			return null;
		}
	}

	public synchronized void pointerDown(int pointer, float x, float y) {
		queuePointer("down", pointer, x, y);
	}

	public synchronized void pointerMove(int pointer, float x, float y) {
		queuePointer("move", pointer, x, y);
	}

	public synchronized void pointerUp(int pointer) {
		queuePointer("up", pointer, 0f, 0f);
	}

	private void queuePointer(String type, int pointer, float x, float y) {
		if (handle == 0) {
			return;
		}
		try {
			JSONObject event = new JSONObject();
			event.put("type", type);
			event.put("pointer", pointer);
			event.put("x", x);
			event.put("y", y);
			pendingInputs.put(event);
		} catch (JSONException exception) {
			Log.e(TAG, "Cannot queue Rust pointer event", exception);
		}
	}

	public synchronized JSONObject step() throws IOException {
		if (handle == 0) {
			throw new IOException("Rust runtime is closed");
		}
		JSONArray inputs = pendingInputs;
		pendingInputs = new JSONArray();
		try {
			JSONObject snapshot = new JSONObject(RustroidBridge.stepRuntime(handle, inputs.toString()));
			if (!"ok".equals(snapshot.optString("status"))) {
				throw new IOException(snapshot.optString("error", "Rust runtime step failed"));
			}
			lastSnapshot = snapshot;
			return snapshot;
		} catch (JSONException exception) {
			throw new IOException("Invalid Rust snapshot", exception);
		}
	}

	public synchronized JSONObject exportUserData() throws IOException {
		if (lastSnapshot != null && lastSnapshot.optBoolean("finished") && lastSnapshot.has("userData")) {
			return lastSnapshot;
		}
		if (handle == 0) {
			throw new IOException("Rust runtime is closed");
		}
		try {
			JSONObject snapshot = new JSONObject(RustroidBridge.exportRuntimeUserData(handle));
			if (!"ok".equals(snapshot.optString("status"))) {
				throw new IOException(snapshot.optString("error", "Rust user data export failed"));
			}
			lastSnapshot = snapshot;
			return snapshot;
		} catch (JSONException exception) {
			throw new IOException("Invalid Rust user data snapshot", exception);
		}
	}

	public synchronized boolean isActive() {
		return handle != 0;
	}

	@Override
	public synchronized void close() {
		if (handle == 0) {
			return;
		}
		long closingHandle = handle;
		handle = 0;
		pendingInputs = new JSONArray();
		RustroidBridge.closeRuntime(closingHandle);
	}
}
