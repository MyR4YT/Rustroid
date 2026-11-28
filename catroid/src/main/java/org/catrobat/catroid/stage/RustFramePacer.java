/*
 * Catroid: An on-device visual programming system for Android devices
 * Copyright (C) 2010-2026 The Catrobat Team
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU Affero General Public License as
 * published by the Free Software Foundation, either version 3 of the
 * License, or (at your option) any later version.
 */
package org.catrobat.catroid.stage;

/** Converte tempo real em passos lógicos configuráveis, sem depender do FPS renderizado. */
public final class RustFramePacer {
	private static final double MAX_FRAME_SECONDS = 0.25;
	private static final int DEFAULT_MAX_STEPS_PER_RENDER = 8;
	private static final int ABSOLUTE_MAX_STEPS_PER_RENDER = 256;

	private int targetTps = 60;
	private double accumulator;

	public void setTargetTps(int targetTps) {
		this.targetTps = Math.max(0, targetTps);
		reset();
	}

	public int getTargetTps() {
		return targetTps;
	}

	public boolean isUnlimited() {
		return targetTps == 0;
	}

	public int advance(float deltaSeconds) {
		if (isUnlimited()) {
			accumulator = 0.0;
			return 1;
		}
		if (!Float.isFinite(deltaSeconds) || deltaSeconds < 0f) {
			deltaSeconds = 0f;
		}
		accumulator += Math.min(deltaSeconds, MAX_FRAME_SECONDS);
		double stepSeconds = 1.0 / targetTps;
		int steps = (int) (accumulator / stepSeconds);
		long scaledMaximum = ((long) targetTps + 7) / 8;
		int maximum = (int) Math.max(DEFAULT_MAX_STEPS_PER_RENDER,
				Math.min(ABSOLUTE_MAX_STEPS_PER_RENDER, scaledMaximum));
		if (steps > maximum) {
			accumulator = 0.0;
			return maximum;
		}
		accumulator -= steps * stepSeconds;
		return steps;
	}

	public double getInterpolationAlpha() {
		if (isUnlimited()) {
			return 1.0;
		}
		return Math.max(0.0, Math.min(1.0, accumulator * targetTps));
	}

	public void reset() {
		accumulator = 0.0;
	}
}
