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

/**
 * Converts between Pocket Code's centered, Y-up world and Android's top-left, Y-down view.
 * Camera coordinates use the same world units as the stage's OrthographicCamera.
 */
public final class VisualPlacementCoordinateConverter {
	private float viewportWidth;
	private float viewportHeight;
	private final float horizontalScale;
	private final float verticalScale;
	private float cameraX;
	private float cameraY;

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
		return worldToSceneX(worldX) + getCameraTranslationX();
	}

	public float worldToScreenY(float worldY) {
		return worldToSceneY(worldY) + getCameraTranslationY();
	}

	public float screenToWorldX(float screenX) {
		return cameraX + (screenX - viewportWidth / 2f) / horizontalScale;
	}

	public float screenToWorldY(float screenY) {
		return cameraY - (screenY - viewportHeight / 2f) / verticalScale;
	}

	public float screenDeltaToWorldX(float deltaX) {
		return deltaX / horizontalScale;
	}

	public float screenDeltaToWorldY(float deltaY) {
		return -deltaY / verticalScale;
	}

	public void panCameraByScreenDelta(float deltaX, float deltaY) {
		cameraX -= screenDeltaToWorldX(deltaX);
		cameraY += deltaY / verticalScale;
	}

	public void centerCameraOn(float worldX, float worldY) {
		cameraX = worldX;
		cameraY = worldY;
	}

	public float getCameraTranslationX() {
		return -cameraX * horizontalScale;
	}

	public float getCameraTranslationY() {
		return cameraY * verticalScale;
	}

	public float getCameraX() {
		return cameraX;
	}

	public float getCameraY() {
		return cameraY;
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
