/*
 * Catroid: An on-device visual programming system for Android devices
 * Copyright (C) 2010-2026 The Catrobat Team
 * (<http://developer.catrobat.org/credits>)
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU Affero General Public License as
 * published by the Free Software Foundation, either version 3 of the
 * License, or (at your option) any later version.
 *
 * An additional term exception under section 7 of the GNU Affero
 * General Public License, version 3, is available at
 * http://developer.catrobat.org/license_additional_term
 *
 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
 * GNU Affero General Public License for more details.
 *
 * You should have received a copy of the GNU Affero General Public License
 * along with this program.  If not, see <http://www.gnu.org/licenses/>.
 */
package org.catrobat.catroid.stage;

import android.opengl.EGL14;
import android.opengl.EGLContext;
import android.opengl.EGLDisplay;
import android.opengl.EGLSurface;

public final class RustVsyncController {
	private static EGLDisplay appliedDisplay;
	private static EGLSurface appliedSurface;
	private static EGLContext appliedContext;
	private static int appliedInterval = Integer.MIN_VALUE;

	private RustVsyncController() {
	}

	public static boolean ensureSwapInterval(int interval) {
		EGLDisplay display = EGL14.eglGetCurrentDisplay();
		EGLSurface surface = EGL14.eglGetCurrentSurface(EGL14.EGL_DRAW);
		EGLContext context = EGL14.eglGetCurrentContext();
		if (display == null || EGL14.EGL_NO_DISPLAY.equals(display)
				|| surface == null || EGL14.EGL_NO_SURFACE.equals(surface)
				|| context == null || EGL14.EGL_NO_CONTEXT.equals(context)) {
			return false;
		}
		if (display.equals(appliedDisplay) && surface.equals(appliedSurface)
				&& context.equals(appliedContext) && appliedInterval == interval) {
			return true;
		}
		boolean applied = EGL14.eglSwapInterval(display, interval);
		if (applied) {
			appliedDisplay = display;
			appliedSurface = surface;
			appliedContext = context;
			appliedInterval = interval;
		}
		return applied;
	}
}
