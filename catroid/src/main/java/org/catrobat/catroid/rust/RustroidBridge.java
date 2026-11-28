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

/**
 * Fronteira segura com libcatroid_android.so. A ausência da biblioteca nunca
 * impede o Pocket Code de iniciar; os chamadores podem usar o fallback Java.
 */
public final class RustroidBridge {
	private static final boolean AVAILABLE;

	static {
		boolean loaded;
		try {
			System.loadLibrary("catroid_android");
			loaded = true;
		} catch (UnsatisfiedLinkError | SecurityException exception) {
			loaded = false;
		}
		AVAILABLE = loaded;
	}

	private RustroidBridge() {
	}

	public static boolean isAvailable() {
		return AVAILABLE;
	}

	public static String version() {
		return AVAILABLE ? nativeVersion() : "unavailable";
	}

	public static String evaluateTokens(String tokensJson) {
		if (!AVAILABLE) {
			return "{\"status\":\"error\",\"error\":\"native library unavailable\"}";
		}
		return nativeEvaluateTokens(tokensJson);
	}

	public static String runCatrobat(String path, String scene, int maxFrames) {
		if (!AVAILABLE) {
			return "{\"status\":\"error\",\"error\":\"native library unavailable\"}";
		}
		return nativeRunCatrobat(path, scene == null ? "" : scene, maxFrames);
	}

	public static String createRuntime(String projectPath, String scene) {
		if (!AVAILABLE) {
			return "{\"status\":\"error\",\"error\":\"native library unavailable\"}";
		}
		return nativeCreateRuntime(projectPath, scene == null ? "" : scene);
	}

	public static String stepRuntime(long handle, String inputsJson) {
		if (!AVAILABLE) {
			return "{\"status\":\"error\",\"error\":\"native library unavailable\"}";
		}
		return nativeStepRuntime(handle, inputsJson);
	}

	public static String exportRuntimeUserData(long handle) {
		if (!AVAILABLE) {
			return "{\"status\":\"error\",\"error\":\"native library unavailable\"}";
		}
		return nativeExportRuntimeUserData(handle);
	}

	public static String closeRuntime(long handle) {
		if (!AVAILABLE) {
			return "{\"status\":\"error\",\"error\":\"native library unavailable\"}";
		}
		return nativeCloseRuntime(handle);
	}

	private static native String nativeCreateRuntime(String projectPath, String scene);

	private static native String nativeStepRuntime(long handle, String inputsJson);

	private static native String nativeExportRuntimeUserData(long handle);

	private static native String nativeCloseRuntime(long handle);

	private static native String nativeVersion();

	private static native String nativeEvaluateTokens(String tokensJson);

	private static native String nativeRunCatrobat(String path, String scene, int maxFrames);
}
