/*
 * Catroid: An on-device visual programming system for Android devices
 * Copyright (C) 2010-2025 The Catrobat Team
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

import android.view.MotionEvent;
import android.widget.ImageView;

public class VisualPlacementTouchListener {
	private static final int INVALID_POINTER_ID = -1;
	private static final long NO_TAP = Long.MIN_VALUE;
	private static final long DOUBLE_TAP_TIMEOUT_MS = 300;
	private static final float TOUCH_SLOP_SQUARED = 24f * 24f;
	private static final float DOUBLE_TAP_DISTANCE_SQUARED = 100f * 100f;

	private Mode mode = Mode.IDLE;
	private int primaryPointerId = INVALID_POINTER_ID;
	private int secondaryPointerId = INVALID_POINTER_ID;
	private float downX;
	private float downY;
	private float previousX;
	private float previousY;
	private float previousPointerDistance;
	private boolean doubleTapArmed;
	private boolean multiTouchGesture;
	private long lastTapTime = NO_TAP;
	private float lastTapX;
	private float lastTapY;

	public boolean onTouch(ImageView imageView, MotionEvent event, CoordinateInterface coordinateInterface) {
		switch (event.getActionMasked()) {
			case MotionEvent.ACTION_DOWN:
				handleDown(event);
				break;
			case MotionEvent.ACTION_POINTER_DOWN:
				handlePointerDown(event);
				break;
			case MotionEvent.ACTION_MOVE:
				handleMove(event, coordinateInterface);
				break;
			case MotionEvent.ACTION_POINTER_UP:
				handlePointerUp(event);
				break;
			case MotionEvent.ACTION_UP:
				handleUp(event, coordinateInterface);
				break;
			case MotionEvent.ACTION_CANCEL:
				resetGesture();
				lastTapTime = NO_TAP;
				break;
			default:
				return false;
		}
		return true;
	}

	private void handleDown(MotionEvent event) {
		resetGesture();
		primaryPointerId = event.getPointerId(0);
		mode = Mode.TAP;
		downX = event.getX(0);
		downY = event.getY(0);
		previousX = downX;
		previousY = downY;
		doubleTapArmed = isDoubleTapDown(event.getEventTime(), downX, downY);
	}

	private void handlePointerDown(MotionEvent event) {
		if (primaryPointerId == INVALID_POINTER_ID || secondaryPointerId != INVALID_POINTER_ID) {
			return;
		}
		int actionIndex = event.getActionIndex();
		int pointerId = event.getPointerId(actionIndex);
		if (pointerId == primaryPointerId) {
			return;
		}
		secondaryPointerId = pointerId;
		mode = Mode.PAN;
		multiTouchGesture = true;
		doubleTapArmed = false;
		lastTapTime = NO_TAP;
		updatePreviousCentroid(event);
		previousPointerDistance = pointerDistance(event);
	}

	private void handleMove(MotionEvent event, CoordinateInterface coordinateInterface) {
		if (mode == Mode.PAN) {
			int primaryIndex = event.findPointerIndex(primaryPointerId);
			int secondaryIndex = event.findPointerIndex(secondaryPointerId);
			if (primaryIndex < 0 || secondaryIndex < 0) {
				return;
			}
			float currentX = (event.getX(primaryIndex) + event.getX(secondaryIndex)) / 2f;
			float currentY = (event.getY(primaryIndex) + event.getY(secondaryIndex)) / 2f;
			float currentDistance = pointerDistance(event);
			if (previousPointerDistance > 0f && currentDistance > 0f) {
				coordinateInterface.zoomCameraBy(currentDistance / previousPointerDistance, previousX, previousY);
			}
			panCameraBy(currentX - previousX, currentY - previousY, coordinateInterface);
			previousX = currentX;
			previousY = currentY;
			previousPointerDistance = currentDistance;
			return;
		}
		int primaryIndex = event.findPointerIndex(primaryPointerId);
		if (primaryIndex < 0 || (mode != Mode.TAP && mode != Mode.MOVE)) {
			return;
		}
		float currentX = event.getX(primaryIndex);
		float currentY = event.getY(primaryIndex);
		if (mode == Mode.TAP && distanceSquared(currentX - downX, currentY - downY) > TOUCH_SLOP_SQUARED) {
			mode = Mode.MOVE;
			doubleTapArmed = false;
			lastTapTime = NO_TAP;
			dragObjectBy(currentX - downX, currentY - downY, coordinateInterface);
		} else if (mode == Mode.MOVE) {
			dragObjectBy(currentX - previousX, currentY - previousY, coordinateInterface);
		}
		previousX = currentX;
		previousY = currentY;
	}

	private void handlePointerUp(MotionEvent event) {
		if (mode != Mode.PAN) {
			return;
		}
		int liftedPointerId = event.getPointerId(event.getActionIndex());
		if (liftedPointerId != primaryPointerId && liftedPointerId != secondaryPointerId) {
			return;
		}
		int remainingPointerId = liftedPointerId == primaryPointerId ? secondaryPointerId : primaryPointerId;
		int remainingIndex = event.findPointerIndex(remainingPointerId);
		if (remainingIndex >= 0) {
			primaryPointerId = remainingPointerId;
			secondaryPointerId = INVALID_POINTER_ID;
			mode = Mode.MOVE;
			previousX = event.getX(remainingIndex);
			previousY = event.getY(remainingIndex);
		} else {
			resetGesture();
		}
	}

	private void handleUp(MotionEvent event, CoordinateInterface coordinateInterface) {
		int primaryIndex = event.findPointerIndex(primaryPointerId);
		if (primaryIndex < 0) {
			resetGesture();
			return;
		}
		float currentX = event.getX(primaryIndex);
		float currentY = event.getY(primaryIndex);
		if (mode == Mode.MOVE) {
			dragObjectBy(currentX - previousX, currentY - previousY, coordinateInterface);
		} else if (mode == Mode.TAP && !multiTouchGesture) {
			boolean isTap = event.getEventTime() - event.getDownTime() <= DOUBLE_TAP_TIMEOUT_MS;
			if (doubleTapArmed && isTap) {
				coordinateInterface.placeObjectAt(currentX, currentY);
				lastTapTime = NO_TAP;
			} else if (isTap) {
				lastTapTime = event.getEventTime();
				lastTapX = currentX;
				lastTapY = currentY;
			} else {
				lastTapTime = NO_TAP;
			}
		}
		resetGesture();
	}

	private boolean isDoubleTapDown(long eventTime, float x, float y) {
		return lastTapTime != NO_TAP && eventTime - lastTapTime >= 0
				&& eventTime - lastTapTime <= DOUBLE_TAP_TIMEOUT_MS
				&& distanceSquared(x - lastTapX, y - lastTapY) <= DOUBLE_TAP_DISTANCE_SQUARED;
	}

	private void updatePreviousCentroid(MotionEvent event) {
		int primaryIndex = event.findPointerIndex(primaryPointerId);
		int secondaryIndex = event.findPointerIndex(secondaryPointerId);
		if (primaryIndex >= 0 && secondaryIndex >= 0) {
			previousX = (event.getX(primaryIndex) + event.getX(secondaryIndex)) / 2f;
			previousY = (event.getY(primaryIndex) + event.getY(secondaryIndex)) / 2f;
		}
	}

	private void dragObjectBy(float deltaX, float deltaY, CoordinateInterface coordinateInterface) {
		if (deltaX != 0f || deltaY != 0f) {
			coordinateInterface.dragObjectBy(deltaX, deltaY);
		}
	}

	private void panCameraBy(float deltaX, float deltaY, CoordinateInterface coordinateInterface) {
		if (deltaX != 0f || deltaY != 0f) {
			coordinateInterface.panCameraBy(deltaX, deltaY);
		}
	}

	private void resetGesture() {
		mode = Mode.IDLE;
		primaryPointerId = INVALID_POINTER_ID;
		secondaryPointerId = INVALID_POINTER_ID;
		doubleTapArmed = false;
		multiTouchGesture = false;
	}

	private float pointerDistance(MotionEvent event) {
		int primaryIndex = event.findPointerIndex(primaryPointerId);
		int secondaryIndex = event.findPointerIndex(secondaryPointerId);
		if (primaryIndex < 0 || secondaryIndex < 0) {
			return 0f;
		}
		float deltaX = event.getX(primaryIndex) - event.getX(secondaryIndex);
		float deltaY = event.getY(primaryIndex) - event.getY(secondaryIndex);
		return (float) Math.sqrt(deltaX * deltaX + deltaY * deltaY);
	}

	private static float distanceSquared(float deltaX, float deltaY) {
		return deltaX * deltaX + deltaY * deltaY;
	}

	public enum Mode {IDLE, MOVE, TAP, PAN}
}
