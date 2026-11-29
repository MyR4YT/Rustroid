/*
 * Catroid: An on-device visual programming system for Android devices
 * Copyright (C) 2010-2026 The Catrobat Team
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU Affero General Public License as
 * published by the Free Software Foundation, either version 3 of the
 * License, or (at your option) any later version.
 *
 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
 * GNU Affero General Public License for more details.
 */
package org.catrobat.catroid.stage;

import java.util.Collections;
import java.util.HashMap;
import java.util.Map;
import java.util.Set;

/** Mantém a origem da interpolação durante todos os passos lógicos de um mesmo render. */
public final class RustPoseInterpolator {
	private final Map<String, Pose> previousPoses = new HashMap<>();
	private final Map<String, Pose> currentPoses = new HashMap<>();

	public void reset() {
		previousPoses.clear();
		currentPoses.clear();
	}

	public void beginLogicBatch() {
		previousPoses.clear();
		previousPoses.putAll(currentPoses);
	}

	public void beginSnapshot() {
		currentPoses.clear();
	}

	public void put(String name, double x, double y, double direction) {
		currentPoses.put(name, new Pose(x, y, direction));
	}

	public Set<String> currentNames() {
		return Collections.unmodifiableSet(currentPoses.keySet());
	}

	public Pose interpolate(String name, double alpha) {
		Pose current = currentPoses.get(name);
		if (current == null) {
			return null;
		}
		Pose previous = previousPoses.get(name);
		if (previous == null) {
			return current;
		}
		double fraction = Math.max(0.0, Math.min(1.0, alpha));
		double directionDelta = ((current.direction - previous.direction + 540.0) % 360.0) - 180.0;
		return new Pose(
				interpolate(previous.x, current.x, fraction),
				interpolate(previous.y, current.y, fraction),
				previous.direction + directionDelta * fraction);
	}

	private static double interpolate(double previous, double current, double fraction) {
		return previous + (current - previous) * fraction;
	}

	public static final class Pose {
		public final double x;
		public final double y;
		public final double direction;

		private Pose(double x, double y, double direction) {
			this.x = x;
			this.y = y;
			this.direction = direction;
		}
	}
}
