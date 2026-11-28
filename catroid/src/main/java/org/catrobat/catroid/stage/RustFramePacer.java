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

/** Converte tempo real em passos lógicos fixos, sem depender do FPS renderizado. */
public final class RustFramePacer {
	static final double STEP_SECONDS = 1.0 / 60.0;
	static final int MAX_STEPS_PER_RENDER = 8;
	private static final double MAX_FRAME_SECONDS = 0.25;
	private double accumulator;

	public int advance(float deltaSeconds) {
		if (!Float.isFinite(deltaSeconds) || deltaSeconds < 0f) {
			deltaSeconds = 0f;
		}
		accumulator += Math.min(deltaSeconds, MAX_FRAME_SECONDS);
		int steps = (int) (accumulator / STEP_SECONDS);
		if (steps > MAX_STEPS_PER_RENDER) {
			accumulator = 0.0;
			return MAX_STEPS_PER_RENDER;
		}
		accumulator -= steps * STEP_SECONDS;
		return steps;
	}

	public double getInterpolationAlpha() {
		return Math.max(0.0, Math.min(1.0, accumulator / STEP_SECONDS));
	}

	public void reset() {
		accumulator = 0.0;
	}
}
