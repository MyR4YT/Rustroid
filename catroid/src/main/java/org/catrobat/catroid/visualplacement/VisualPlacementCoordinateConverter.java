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

package org.catrobat.catroid.visualplacement;

/** Converts between Pocket Code's centered, Y-up world and Android's top-left, Y-down view. */
public final class VisualPlacementCoordinateConverter {
	public static final float MIN_ZOOM = 0.25f;
	public static final float MAX_ZOOM = 8.0f;

	private float viewportWidth;
	private float viewportHeight;
	private final float horizontalScale;
	private final float verticalScale;
	private float cameraX;
	private float cameraY;
	private float zoomFactor = 1.0f;

	public VisualPlacementCoordinateConverter(float viewportWidth, float viewportHeight,
			float horizontalScale, float verticalScale) {
		if (!isPositiveFinite(horizontalScale) || !isPositiveFinite(verticalScale)) {
			throw new IllegalArgumentException("World-to-screen scales must be positive and finite");
		}
		this.horizontalScale = horizontalScale;
		this.verticalScale = verticalScale;
		setViewportSize(viewportWidth, viewportHeight);
	}

	public void setViewportSize(float viewportWidth, float viewportHeight) {
		if (!isPositiveFinite(viewportWidth) || !isPositiveFinite(viewportHeight)) {
			throw new IllegalArgumentException("Viewport dimensions must be positive and finite");
		}
		this.viewportWidth = viewportWidth;
		this.viewportHeight = viewportHeight;
	}

	public float worldToSceneX(float worldX) {
		return viewportWidth / 2f + worldX * horizontalScale;
	}

	public float worldToSceneY(float worldY) {
		return viewportHeight / 2f - worldY * verticalScale;
	}

	public float worldToScreenX(float worldX) {
		return viewportWidth / 2f + worldX * horizontalScale * zoomFactor + getCameraTranslationX();
	}

	public float worldToScreenY(float worldY) {
		return viewportHeight / 2f - worldY * verticalScale * zoomFactor + getCameraTranslationY();
	}

	public float screenToWorldX(float screenX) {
		return cameraX + (screenX - viewportWidth / 2f) / (horizontalScale * zoomFactor);
	}

	public float screenToWorldY(float screenY) {
		return cameraY - (screenY - viewportHeight / 2f) / (verticalScale * zoomFactor);
	}

	public float screenDeltaToWorldX(float deltaX) {
		return deltaX / (horizontalScale * zoomFactor);
	}

	public float screenDeltaToWorldY(float deltaY) {
		return -deltaY / (verticalScale * zoomFactor);
	}

	public void panCameraByScreenDelta(float deltaX, float deltaY) {
		cameraX -= screenDeltaToWorldX(deltaX);
		cameraY += deltaY / (verticalScale * zoomFactor);
	}

	public void zoomCameraByScreenFactor(float factor, float focusX, float focusY) {
		if (!isPositiveFinite(factor)) {
			return;
		}
		float worldX = screenToWorldX(focusX);
		float worldY = screenToWorldY(focusY);
		zoomFactor = Math.max(MIN_ZOOM, Math.min(MAX_ZOOM, zoomFactor * factor));
		cameraX = worldX - (focusX - viewportWidth / 2f) / (horizontalScale * zoomFactor);
		cameraY = worldY + (focusY - viewportHeight / 2f) / (verticalScale * zoomFactor);
	}

	public void centerCameraOn(float worldX, float worldY) {
		cameraX = worldX;
		cameraY = worldY;
	}

	public float getCameraTranslationX() {
		return -cameraX * horizontalScale * zoomFactor;
	}

	public float getCameraTranslationY() {
		return cameraY * verticalScale * zoomFactor;
	}

	public float getCameraX() {
		return cameraX;
	}

	public float getCameraY() {
		return cameraY;
	}

	public float getZoomFactor() {
		return zoomFactor;
	}

	public float getViewportWidth() {
		return viewportWidth;
	}

	public float getViewportHeight() {
		return viewportHeight;
	}

	private static boolean isPositiveFinite(float value) {
		return value > 0f && !Float.isInfinite(value) && !Float.isNaN(value);
	}
}
