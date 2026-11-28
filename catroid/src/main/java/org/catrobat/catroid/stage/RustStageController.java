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

import android.util.Log;

import com.badlogic.gdx.graphics.Color;
import com.badlogic.gdx.scenes.scene2d.Stage;
import com.badlogic.gdx.scenes.scene2d.ui.Label;
import com.badlogic.gdx.utils.Align;

import org.catrobat.catroid.common.LookData;
import org.catrobat.catroid.common.SoundInfo;
import org.catrobat.catroid.content.Project;
import org.catrobat.catroid.content.Scene;
import org.catrobat.catroid.content.Sprite;
import org.catrobat.catroid.io.SoundManager;
import org.catrobat.catroid.rust.RustRuntimeSession;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.IOException;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.Iterator;
import java.util.List;
import java.util.Map;
import java.util.Set;

/** Aplica snapshots Rust aos atores libGDX sem iniciar nenhum script Java. */
public final class RustStageController {
	private static final String TAG = "RustStageController";
	private final Project project;
	private final RustRuntimeSession session;
	private final Map<String, Sprite> visualSprites = new HashMap<>();
	private final Map<String, Sprite> clones = new HashMap<>();
	private final Map<String, Label> textOverlays = new HashMap<>();
	private final Map<String, VisualPose> previousPoses = new HashMap<>();
	private final Map<String, VisualPose> currentPoses = new HashMap<>();
	private final com.badlogic.gdx.graphics.g2d.BitmapFont overlayFont =
			new com.badlogic.gdx.graphics.g2d.BitmapFont();
	private List<Sprite> definitions = new ArrayList<>();
	private String lastUnsupported = "";

	private RustStageController(Project project, RustRuntimeSession session) {
		this.project = project;
		this.session = session;
	}

	public static RustStageController tryCreate(Project project, Scene scene) {
		RustRuntimeSession session = RustRuntimeSession.create(
				project.getDirectory().getAbsolutePath(), scene.getName());
		if (session == null) {
			return null;
		}
		Log.i(TAG, "RUST_RUNTIME_ACTIVE scene=" + scene.getName());
		return new RustStageController(project, session);
	}

	public void resetVisuals(Scene scene, List<Sprite> sprites) {
		definitions = new ArrayList<>(sprites);
		visualSprites.clear();
		clones.clear();
		textOverlays.clear();
		previousPoses.clear();
		currentPoses.clear();
		for (Sprite sprite : definitions) {
			visualSprites.put(sprite.getName(), sprite);
		}
		Log.i(TAG, "RUST_RUNTIME_SCENE scene=" + scene.getName());
	}

	public JSONObject step() throws IOException {
		return session.step();
	}

	public void applySnapshot(Stage stage, List<Sprite> sprites, JSONObject snapshot) throws JSONException {
		updatePoses(snapshot.getJSONArray("sprites"));
		syncSprites(stage, sprites, snapshot.getJSONArray("sprites"));
		syncTextOverlays(stage, snapshot.optJSONArray("textOverlays"));
		syncSounds(snapshot.optJSONArray("newSounds"), false);
		syncSounds(snapshot.optJSONArray("stoppedSounds"), true);
		JSONArray unsupported = snapshot.optJSONArray("unsupportedBricks");
		if (unsupported != null && unsupported.length() > 0) {
			String current = unsupported.toString();
			if (!current.equals(lastUnsupported)) {
				lastUnsupported = current;
				Log.w(TAG, "RUST_RUNTIME_UNSUPPORTED " + current);
			}
		}
	}

	private void updatePoses(JSONArray states) {
		previousPoses.clear();
		previousPoses.putAll(currentPoses);
		currentPoses.clear();
		for (int index = 0; index < states.length(); index++) {
			JSONObject state = states.optJSONObject(index);
			if (state != null) {
				currentPoses.put(state.optString("name"), new VisualPose(
						state.optDouble("x"), state.optDouble("y"), state.optDouble("direction", 90.0)));
			}
		}
		if (previousPoses.isEmpty()) {
			previousPoses.putAll(currentPoses);
		}
	}

	public void interpolateVisuals(double alpha) {
		double fraction = Math.max(0.0, Math.min(1.0, alpha));
		for (Map.Entry<String, VisualPose> entry : currentPoses.entrySet()) {
			VisualPose previous = previousPoses.get(entry.getKey());
			Sprite sprite = visualSprites.get(entry.getKey());
			if (previous == null || sprite == null) {
				continue;
			}
			VisualPose current = entry.getValue();
			sprite.look.setXInUserInterfaceDimensionUnit(
					(float) interpolate(previous.x, current.x, fraction));
			sprite.look.setYInUserInterfaceDimensionUnit(
					(float) interpolate(previous.y, current.y, fraction));
			double directionDelta = ((current.direction - previous.direction + 540.0) % 360.0) - 180.0;
			sprite.look.setMotionDirectionInUserInterfaceDimensionUnit(
					(float) (previous.direction + directionDelta * fraction));
		}
	}

	private static double interpolate(double previous, double current, double fraction) {
		return previous + (current - previous) * fraction;
	}

	private void syncSprites(Stage stage, List<Sprite> sprites, JSONArray states) throws JSONException {
		Set<String> present = new HashSet<>();
		for (int index = 0; index < states.length(); index++) {
			JSONObject state = states.getJSONObject(index);
			String name = state.getString("name");
			present.add(name);
			Sprite sprite = visualSprites.get(name);
			if (sprite == null) {
				int definitionIndex = state.getInt("definitionIndex");
				if (definitionIndex < 0 || definitionIndex >= definitions.size()) {
					continue;
				}
				sprite = createVisualClone(name, definitions.get(definitionIndex));
				visualSprites.put(name, sprite);
				clones.put(name, sprite);
				sprites.add(sprite);
				stage.addActor(sprite.look);
			}
			syncLook(sprite, state);
		}
		Iterator<Map.Entry<String, Sprite>> iterator = clones.entrySet().iterator();
		while (iterator.hasNext()) {
			Map.Entry<String, Sprite> entry = iterator.next();
			if (!present.contains(entry.getKey())) {
				Sprite clone = entry.getValue();
				clone.look.remove();
				sprites.remove(clone);
				visualSprites.remove(entry.getKey());
				iterator.remove();
			}
		}
	}

	private Sprite createVisualClone(String name, Sprite original) {
		Sprite clone = new Sprite(name);
		clone.isClone = true;
		clone.myOriginal = original.isClone ? original.myOriginal : original;
		for (LookData look : original.getLookList()) {
			clone.getLookList().add(new LookData(look.getName(), look.getFile()));
		}
		clone.getSoundList().addAll(original.getSoundList());
		clone.look.createBrightnessContrastHueShader();
		if (!clone.getLookList().isEmpty()) {
			clone.look.setLookData(clone.getLookList().get(0));
		}
		return clone;
	}

	private void syncLook(Sprite sprite, JSONObject state) {
		int lookIndex = state.optInt("lookIndex", -1);
		if (lookIndex >= 0 && lookIndex < sprite.getLookList().size()
				&& sprite.look.getLookData() != sprite.getLookList().get(lookIndex)) {
			sprite.look.setLookData(sprite.getLookList().get(lookIndex));
		}
		int rotationStyle = state.optInt("rotationStyle", 1);
		if (sprite.look.getRotationMode() != rotationStyle) {
			sprite.look.setRotationMode(rotationStyle);
		}
		setIfDifferent(sprite.look.getMotionDirectionInUserInterfaceDimensionUnit(),
				(float) state.optDouble("direction", 90.0), sprite.look::setMotionDirectionInUserInterfaceDimensionUnit);
		setIfDifferent(sprite.look.getSizeInUserInterfaceDimensionUnit(),
				(float) state.optDouble("size", 100.0), sprite.look::setSizeInUserInterfaceDimensionUnit);
		setIfDifferent(sprite.look.getXInUserInterfaceDimensionUnit(),
				(float) state.optDouble("x"), sprite.look::setXInUserInterfaceDimensionUnit);
		setIfDifferent(sprite.look.getYInUserInterfaceDimensionUnit(),
				(float) state.optDouble("y"), sprite.look::setYInUserInterfaceDimensionUnit);
		setIfDifferent(sprite.look.getTransparencyInUserInterfaceDimensionUnit(),
				(float) state.optDouble("transparency"), sprite.look::setTransparencyInUserInterfaceDimensionUnit);
		setIfDifferent(sprite.look.getBrightnessInUserInterfaceDimensionUnit(),
				(float) state.optDouble("brightness", 100.0), sprite.look::setBrightnessInUserInterfaceDimensionUnit);
		setIfDifferent(sprite.look.getColorInUserInterfaceDimensionUnit(),
				(float) state.optDouble("color"), sprite.look::setColorInUserInterfaceDimensionUnit);
		sprite.look.setVisible(state.optBoolean("visible", true)
				&& state.optBoolean("lookVisible", true));
		int zIndex = state.optInt("zIndex", 0);
		if (sprite.look.getZIndex() != zIndex) {
			sprite.look.setZIndex(zIndex);
		}
	}

	private void setIfDifferent(float current, float target, FloatSetter setter) {
		if (Math.abs(current - target) > 0.0001f) {
			setter.set(target);
		}
	}

	private void syncTextOverlays(Stage stage, JSONArray overlays) {
		Set<String> present = new HashSet<>();
		if (overlays != null) {
			for (int index = 0; index < overlays.length(); index++) {
				JSONObject overlay = overlays.optJSONObject(index);
				if (overlay == null) {
					continue;
				}
				String key = overlay.optString("sprite") + ":" + overlay.optString("variable");
				present.add(key);
				Label label = textOverlays.get(key);
				if (label == null) {
					label = new Label("", new Label.LabelStyle(overlayFont, Color.WHITE));
					textOverlays.put(key, label);
					stage.addActor(label);
				}
				label.setText(overlay.optString("text"));
				label.setPosition((float) overlay.optDouble("x"), (float) overlay.optDouble("y"));
				label.setFontScale(2f * (float) overlay.optDouble("relativeSize", 1.0));
				label.setColor(parseColor(overlay.optString("color", "#FFFFFFFF")));
				switch (overlay.optInt("alignment", 1)) {
					case 0:
						label.setAlignment(Align.left);
						break;
					case 2:
						label.setAlignment(Align.right);
						break;
					default:
						label.setAlignment(Align.center);
						break;
				}
			}
		}
		Iterator<Map.Entry<String, Label>> iterator = textOverlays.entrySet().iterator();
		while (iterator.hasNext()) {
			Map.Entry<String, Label> entry = iterator.next();
			if (!present.contains(entry.getKey())) {
				entry.getValue().remove();
				iterator.remove();
			}
		}
	}

	private Color parseColor(String value) {
		try {
			String hex = value.startsWith("#") ? value.substring(1) : value;
			if (hex.length() == 6) {
				hex += "FF";
			}
			return Color.valueOf(hex);
		} catch (IllegalArgumentException exception) {
			return Color.WHITE;
		}
	}

	private void syncSounds(JSONArray sounds, boolean stop) {
		if (sounds == null) {
			return;
		}
		for (int index = 0; index < sounds.length(); index++) {
			JSONObject event = sounds.optJSONObject(index);
			if (event == null) {
				continue;
			}
			Sprite sprite = visualSprites.get(event.optString("sprite"));
			if (sprite == null) {
				continue;
			}
			for (SoundInfo sound : sprite.getSoundList()) {
				boolean matches = sound.getFile().getName().equals(event.optString("fileName"))
						|| sound.getName().equals(event.optString("sound"));
				if (matches) {
					if (stop) {
						SoundManager.getInstance().stopSameSoundInSprite(sound.getFile().getAbsolutePath(), sprite);
					} else {
						SoundManager.getInstance().playSoundFile(sound.getFile().getAbsolutePath(), sprite);
					}
					break;
				}
			}
		}
	}

	public void pointerDown(int pointer, float x, float y) {
		session.pointerDown(pointer, x, y);
	}

	public void pointerMove(int pointer, float x, float y) {
		session.pointerMove(pointer, x, y);
	}

	public void pointerUp(int pointer) {
		session.pointerUp(pointer);
	}

	public boolean isActive() {
		return session.isActive();
	}

	public void close() {
		try {
			JSONObject snapshot = session.exportUserData();
			RustUserDataSync.sync(project, snapshot.optJSONObject("userData"));
		} catch (IOException exception) {
			Log.w(TAG, "Could not synchronize Rust user data with the editor", exception);
		} finally {
			session.close();
			textOverlays.clear();
			overlayFont.dispose();
		}
	}

	private static final class VisualPose {
		private final double x;
		private final double y;
		private final double direction;

		private VisualPose(double x, double y, double direction) {
			this.x = x;
			this.y = y;
			this.direction = direction;
		}
	}

	private interface FloatSetter {
		void set(float value);
	}
}
