/*
 * Catroid: An on-device visual programming system for Android devices
 * Copyright (C) 2010-2026 The Catrobat Team
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU Affero General Public License as
 * published by the Free Software Foundation, either version 3 of the
 * License, or (at your option) any later version.
 */
package org.catrobat.catroid.test.rust;

import android.content.Context;
import android.content.SharedPreferences;
import android.preference.PreferenceManager;
import android.view.MotionEvent;

import com.badlogic.gdx.graphics.Pixmap;
import com.badlogic.gdx.graphics.Texture;
import com.badlogic.gdx.graphics.g2d.TextureRegion;

import org.catrobat.catroid.ProjectManager;
import org.catrobat.catroid.common.LookData;
import org.catrobat.catroid.content.bricks.NoteBrick;
import org.catrobat.catroid.content.bricks.ProjectDefinedBrick;
import org.catrobat.catroid.content.bricks.UserDefinedBrick;
import org.catrobat.catroid.content.Project;
import org.catrobat.catroid.content.ProjectDefinedScript;
import org.catrobat.catroid.content.Scene;
import org.catrobat.catroid.content.StartScript;
import org.catrobat.catroid.content.Sprite;
import org.catrobat.catroid.formulaeditor.UserDictionary;
import org.catrobat.catroid.formulaeditor.UserList;
import org.catrobat.catroid.formulaeditor.UserVariable;
import org.catrobat.catroid.io.XstreamSerializer;
import org.catrobat.catroid.rust.RustRuntimeSession;
import org.catrobat.catroid.rust.RustroidBridge;
import org.catrobat.catroid.stage.RustFramePacer;
import org.catrobat.catroid.ui.recyclerview.controller.BrickController;
import org.catrobat.catroid.stage.RustPoseInterpolator;
import org.catrobat.catroid.stage.RustSharedLookData;
import org.catrobat.catroid.stage.RustUserDataSync;
import org.catrobat.catroid.visualplacement.CoordinateInterface;
import org.catrobat.catroid.visualplacement.VisualPlacementActivity;
import org.catrobat.catroid.visualplacement.VisualPlacementCoordinateConverter;
import org.catrobat.catroid.visualplacement.legacy.LegacyVisualPlacementActivity;
import org.catrobat.catroid.visualplacement.VisualPlacementTouchListener;
import org.json.JSONArray;
import org.json.JSONObject;
import org.junit.Test;
import org.junit.runner.RunWith;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.util.Arrays;
import java.util.Collections;
import java.util.Iterator;

import androidx.test.ext.junit.runners.AndroidJUnit4;
import androidx.test.platform.app.InstrumentationRegistry;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNotNull;
import static org.junit.Assert.assertNotSame;
import static org.junit.Assert.assertSame;
import static org.junit.Assert.assertTrue;
import static org.mockito.Mockito.mock;
import static org.mockito.Mockito.when;
import static org.mockito.Mockito.never;
import static org.mockito.Mockito.verify;

@RunWith(AndroidJUnit4.class)
public class RustroidRuntimeSessionTest {
	@Test
	public void persistentRuntimeExecutesRealVariableBricks() throws Exception {
		assertTrue(RustroidBridge.isAvailable());
		Context testContext = InstrumentationRegistry.getInstrumentation().getContext();
		Context targetContext = InstrumentationRegistry.getInstrumentation().getTargetContext();
		File project = copyFixture(testContext, targetContext, "rustroid-runtime.catrobat");
		RustRuntimeSession session = RustRuntimeSession.create(project.getAbsolutePath(), "");
		assertNotNull(session);
		try {
			JSONObject first = session.step();
			JSONObject second = session.step();
			assertTrue(second.getInt("frames") > first.getInt("frames"));
			assertTrue(second.getInt("executedBricks") > 0);
			assertTrue(second.getJSONArray("sprites").length() > 0);
		} finally {
			session.close();
		}
	}

	@Test
	public void persistentRuntimeExecutesListBricks() throws Exception {
		Context testContext = InstrumentationRegistry.getInstrumentation().getContext();
		Context targetContext = InstrumentationRegistry.getInstrumentation().getTargetContext();
		File project = copyFixture(testContext, targetContext, "rustroid-lists.catrobat");
		RustRuntimeSession session = RustRuntimeSession.create(project.getAbsolutePath(), "");
		assertNotNull(session);
		try {
			JSONObject snapshot = null;
			for (int frame = 0; frame < 200; frame++) {
				snapshot = session.step();
				if (snapshot.optBoolean("finished")) {
					break;
				}
			}
			assertNotNull(snapshot);
			assertTrue(snapshot.toString(), snapshot.optBoolean("finished"));
			assertTrue(snapshot.toString(), snapshot.optBoolean("succeeded"));
			assertEquals(28, snapshot.getInt("assertions"));
			assertEquals(28, snapshot.getInt("passedAssertions"));
			JSONObject exported = session.exportUserData();
			JSONObject userData = exported.getJSONObject("userData");
			assertTrue(exported.toString(), containsNonEmptyList(userData));
		} finally {
			session.close();
		}
	}

	@Test
	public void persistentRuntimeExecutesUserDefinedBricks() throws Exception {
		Context testContext = InstrumentationRegistry.getInstrumentation().getContext();
		Context targetContext = InstrumentationRegistry.getInstrumentation().getTargetContext();
		File project = copyFixture(testContext, targetContext, "rustroid-user-defined.catrobat");
		RustRuntimeSession session = RustRuntimeSession.create(project.getAbsolutePath(), "");
		assertNotNull(session);
		try {
			JSONObject snapshot = null;
			for (int frame = 0; frame < 200; frame++) {
				snapshot = session.step();
				if (snapshot.optBoolean("finished")) {
					break;
				}
			}
			assertNotNull(snapshot);
			assertTrue(snapshot.toString(), snapshot.optBoolean("finished"));
			assertTrue(snapshot.toString(), snapshot.optBoolean("succeeded"));
			assertEquals(1, snapshot.getInt("assertions"));
			assertEquals(1, snapshot.getInt("passedAssertions"));
			JSONObject globals = snapshot.getJSONObject("userData").getJSONObject("globalVariables");
			assertEquals(6.0, globals.getDouble("counter"), 0.0);
		} finally {
			session.close();
		}
	}

	@Test
	public void framePacerKeepsLogicRateIndependentFromRenderRate() {
		assertEquals(60, simulateFrames(30, 30));
		assertEquals(60, simulateFrames(60, 60));
		int highRefreshSteps = simulateFrames(144, 144);
		assertTrue(String.valueOf(highRefreshSteps), highRefreshSteps >= 59 && highRefreshSteps <= 60);

		RustFramePacer highTps = new RustFramePacer();
		highTps.setTargetTps(120);
		assertEquals(120, simulateFrames(highTps, 60, 60));
		highTps.setTargetTps(0);
		assertTrue(highTps.isUnlimited());
		assertEquals(1, highTps.advance(0.00001f));
		assertEquals(1.0, highTps.getInterpolationAlpha(), 0.0);

		RustFramePacer pacer = new RustFramePacer();
		assertEquals(8, pacer.advance(1.0f));
		assertTrue(pacer.getInterpolationAlpha() >= 0.0 && pacer.getInterpolationAlpha() < 1.0);
		pacer.reset();
		assertEquals(0.0, pacer.getInterpolationAlpha(), 0.0);
	}

	private static int simulateFrames(int fps, int frameCount) {
		return simulateFrames(new RustFramePacer(), fps, frameCount);
	}

	private static int simulateFrames(RustFramePacer pacer, int fps, int frameCount) {
		int steps = 0;
		for (int frame = 0; frame < frameCount; frame++) {
			steps += pacer.advance(1.0f / fps);
		}
		return steps;
	}

	@Test
	public void poseInterpolatorKeepsOriginAcrossWholeRenderBatch() {
		RustPoseInterpolator poses = new RustPoseInterpolator();
		poses.beginSnapshot();
		poses.put("Peixe", 0.0, 0.0, 90.0);
		poses.beginLogicBatch();
		poses.beginSnapshot();
		poses.put("Peixe", 10.0, 0.0, 90.0);
		poses.beginSnapshot();
		poses.put("Peixe", 20.0, 0.0, 90.0);
		assertEquals(0.0, poses.interpolate("Peixe", 0.0).x, 0.0001);
		assertEquals(10.0, poses.interpolate("Peixe", 0.5).x, 0.0001);
		assertEquals(20.0, poses.interpolate("Peixe", 1.0).x, 0.0001);
		poses.beginSnapshot();
		poses.put("Peixe", 20.0, 0.0, 90.0);
		assertEquals(5.0, poses.interpolate("Peixe", 0.25).x, 0.0001);
	}

	@Test
	public void sharedCloneLooksReuseNativeAssetsWithoutSharingFlipOrDisposal() {
		Pixmap pixmap = mock(Pixmap.class);
		Texture texture = mock(Texture.class);
		when(texture.getWidth()).thenReturn(64);
		when(texture.getHeight()).thenReturn(64);
		TextureRegion sourceRegion = new TextureRegion(texture);
		LookData source = mock(LookData.class);
		when(source.getName()).thenReturn("Peixe");
		when(source.getFile()).thenReturn(new File("peixe.png"));
		when(source.getPixmap()).thenReturn(pixmap);
		when(source.getTextureRegion()).thenReturn(sourceRegion);

		RustSharedLookData shared = new RustSharedLookData(source);
		assertSame("O pixmap deve ser compartilhado", pixmap, shared.getPixmap());
		assertNotSame("O flip precisa de uma TextureRegion independente", sourceRegion, shared.getTextureRegion());
		assertSame("A textura nativa deve ser compartilhada", texture, shared.getTextureRegion().getTexture());
		shared.getTextureRegion().flip(true, false);
		assertTrue("O flip do clone não foi aplicado", shared.getTextureRegion().isFlipX());
		assertFalse("O flip do clone alterou o original", sourceRegion.isFlipX());
		shared.dispose();
		verify(texture, never()).dispose();
		verify(pixmap, never()).dispose();
	}

	@Test
	public void tpsSettingIsSerializedAndZeroRoundTrips() {
		Context targetContext = InstrumentationRegistry.getInstrumentation().getTargetContext();
		Project project = new Project(targetContext, "TPS serialization");
		assertEquals(60, project.getXmlHeader().getTicksPerSecond());
		project.getXmlHeader().setTicksPerSecond(0);
		XstreamSerializer serializer = XstreamSerializer.getInstance();
		String xml = serializer.getXmlAsStringFromProject(project);
		assertTrue(xml, xml.contains("<ticksPerSecond>0</ticksPerSecond>"));
		Project restored = (Project) serializer.getXstream().fromXML(xml);
		assertEquals(0, restored.getXmlHeader().getTicksPerSecond());
		restored.getXmlHeader().setTicksPerSecond(120);
		String updated = serializer.getXmlAsStringFromProject(restored);
		Project updatedProject = (Project) serializer.getXstream().fromXML(updated);
		assertEquals(120, updatedProject.getXmlHeader().getTicksPerSecond());
	}

	@Test
	public void projectDefinedBricksRoundTripWithoutDuplicatingTheBody() {
		Context context = InstrumentationRegistry.getInstrumentation().getTargetContext();
		Project project = new Project(context, "Project blocks");
		Sprite owner = new Sprite("Owner");
		Sprite caller = new Sprite("Caller");
		project.getDefaultScene().addSprite(owner);
		project.getDefaultScene().addSprite(caller);
		ProjectDefinedBrick brick = new ProjectDefinedBrick();
		brick.addLabel("shared");
		project.addProjectDefinedBrick(brick);
		ProjectDefinedScript script = new ProjectDefinedScript(brick.getUserDefinedBrickID(), owner.getName());
		script.addBrick(new NoteBrick("body"));
		project.addProjectDefinedScript(script);
		assertTrue(owner.getScriptList().contains(script));
		assertFalse(caller.getScriptList().contains(script));

		XstreamSerializer serializer = XstreamSerializer.getInstance();
		String xml = serializer.getXmlAsStringFromProject(project);
		String scriptType = "type=\"ProjectDefinedScript\"";
		int first = xml.indexOf(scriptType);
		assertTrue(xml, first >= 0);
		assertEquals(xml, -1, xml.indexOf(scriptType, first + scriptType.length()));
		assertTrue(xml.contains("type=\"ProjectDefinedBrick\""));
		assertTrue(owner.getScriptList().contains(script));

		Project restored = (Project) serializer.getXstream().fromXML(xml);
		restored.attachProjectDefinedScripts();
		ProjectDefinedScript restoredScript = restored.getProjectDefinedScript(brick.getUserDefinedBrickID());
		assertNotNull(restoredScript);
		assertNotNull(restored.getProjectDefinedBrick(brick.getUserDefinedBrickID()));
		assertTrue(restored.getDefaultScene().getSpriteList().get(1).getScriptList().contains(restoredScript));
		assertFalse(restored.getDefaultScene().getSpriteList().get(2).getScriptList().contains(restoredScript));
		assertEquals(1, restoredScript.getBrickList().size());
	}

	@Test
	public void projectDefinedBrickCanBeEditedOnceAndDeletedEverywhere() {
		Context context = InstrumentationRegistry.getInstrumentation().getTargetContext();
		Project project = new Project(context, "Delete project block");
		Sprite owner = new Sprite("Owner");
		Sprite caller = new Sprite("Caller");
		project.getDefaultScene().addSprite(owner);
		project.getDefaultScene().addSprite(caller);
		ProjectDefinedBrick brick = new ProjectDefinedBrick();
		brick.addLabel("shared");
		project.addProjectDefinedBrick(brick);
		ProjectDefinedScript script = new ProjectDefinedScript(brick.getUserDefinedBrickID(), owner.getName());
		project.addProjectDefinedScript(script);
		project.attachProjectDefinedScripts();
		project.attachProjectDefinedScripts();
		assertEquals(1, owner.getScriptList().stream().filter(item -> item instanceof ProjectDefinedScript).count());
		ProjectManager.getInstance().setCurrentProject(project);
		assertSame(brick, owner.getUserDefinedBrickByID(brick.getUserDefinedBrickID()));

		StartScript callerScript = new StartScript();
		caller.addScript(callerScript);
		ProjectDefinedBrick call = new ProjectDefinedBrick(brick);
		call.setCallingBrick(true);
		callerScript.addBrick(call);
		UserDefinedBrick local = new UserDefinedBrick();
		local.addLabel("shared");
		callerScript.addBrick(local);

		new BrickController().delete(Collections.singletonList(script.getScriptBrick()), owner);
		assertTrue(project.getProjectDefinedBrickList().isEmpty());
		assertTrue(project.getProjectDefinedScriptList().isEmpty());
		assertFalse(owner.getScriptList().contains(script));
		assertFalse(callerScript.getBrickList().contains(call));
		assertTrue(callerScript.getBrickList().contains(local));
		String xml = XstreamSerializer.getInstance().getXmlAsStringFromProject(project);
		assertFalse(xml, xml.contains("ProjectDefined"));
	}

	@Test
	public void dictionaryDeclarationsUsePortableXstreamNames() {
		Project project = new Project();
		project.addScene(new Scene("Scene", project));
		project.addUserDictionary(new UserDictionary("save"));
		String xml = XstreamSerializer.getInstance().getXmlAsStringFromProject(project);
		assertTrue(xml.contains("<programDictionaryList>"));
		assertTrue(xml.contains("<userDictionary>"));
		assertFalse(xml.contains("org.catrobat.catroid.formulaeditor.UserDictionary"));
	}

	@Test
	public void editorSyncCopiesGlobalAndLocalValues() throws Exception {
		Project project = new Project();
		project.setName("Editor sync");
		Scene scene = new Scene("Scene", project);
		Sprite sprite = new Sprite("Hero");
		scene.addSprite(sprite);
		project.addScene(scene);

		UserList globalList = new UserList("inventory");
		UserList localList = new UserList("items");
		UserVariable globalVariable = new UserVariable("coins");
		UserVariable localVariable = new UserVariable("lives");
		project.addUserList(globalList);
		project.addUserVariable(globalVariable);
		sprite.addUserList(localList);
		sprite.addUserVariable(localVariable);

		JSONObject userData = new JSONObject();
		userData.put("globalLists", new JSONObject().put("inventory",
				new JSONArray().put(1.0).put("sword")));
		userData.put("globalVariables", new JSONObject().put("coins", 7.0));
		JSONObject sceneData = new JSONObject();
		sceneData.put("spriteLists", new JSONObject().put("Hero",
				new JSONObject().put("items", new JSONArray().put(2.0).put("key"))));
		sceneData.put("spriteVariables", new JSONObject().put("Hero",
				new JSONObject().put("lives", 3.0)));
		userData.put("scenes", new JSONObject().put("Scene", sceneData));

		RustUserDataSync.sync(project, userData);

		assertEquals(Arrays.asList(1.0, "sword"), globalList.getValue());
		assertEquals(Arrays.asList(2.0, "key"), localList.getValue());
		assertEquals(7.0, (Double) globalVariable.getValue(), 0.0);
		assertEquals(3.0, (Double) localVariable.getValue(), 0.0);
	}

	private static boolean containsNonEmptyList(JSONObject userData) throws Exception {
		if (containsNonEmptyListValue(userData.getJSONObject("globalLists"))) {
			return true;
		}
		JSONObject scenes = userData.getJSONObject("scenes");
		Iterator<String> sceneNames = scenes.keys();
		while (sceneNames.hasNext()) {
			JSONObject spriteLists = scenes.getJSONObject(sceneNames.next()).getJSONObject("spriteLists");
			Iterator<String> sprites = spriteLists.keys();
			while (sprites.hasNext()) {
				if (containsNonEmptyListValue(spriteLists.getJSONObject(sprites.next()))) {
					return true;
				}
			}
		}
		return false;
	}

	private static boolean containsNonEmptyListValue(JSONObject lists) throws Exception {
		Iterator<String> names = lists.keys();
		while (names.hasNext()) {
			if (lists.getJSONArray(names.next()).length() > 0) {
				return true;
			}
		}
		return false;
	}

	@Test
	public void visualPlacementCoordinatesRoundTripWithCameraAndPan() {
		VisualPlacementCoordinateConverter converter = new VisualPlacementCoordinateConverter(1000, 500, 2, 4);
		assertEquals(500, converter.worldToScreenX(0), 0.0001);
		assertEquals(250, converter.worldToScreenY(0), 0.0001);
		converter.centerCameraOn(100, 50);
		assertEquals(500, converter.worldToScreenX(100), 0.0001);
		assertEquals(250, converter.worldToScreenY(50), 0.0001);
		converter.panCameraByScreenDelta(20, 40);
		assertEquals(20, converter.getCameraTranslationX() + 200, 0.0001);
		assertEquals(40, converter.getCameraTranslationY() - 200, 0.0001);
		assertEquals(10, converter.screenDeltaToWorldX(20), 0.0001);
		assertEquals(-10, converter.screenDeltaToWorldY(40), 0.0001);
		float worldX = converter.screenToWorldX(333);
		float worldY = converter.screenToWorldY(222);
		assertEquals(333, converter.worldToScreenX(worldX), 0.001);
		assertEquals(222, converter.worldToScreenY(worldY), 0.001);
		converter.zoomCameraByScreenFactor(2, 333, 222);
		assertEquals(2, converter.getZoomFactor(), 0.0001);
		assertEquals(333, converter.worldToScreenX(worldX), 0.001);
		assertEquals(222, converter.worldToScreenY(worldY), 0.001);
	}

	@Test
	public void visualPlacementSceneCoordinatesDoNotApplyZoomTwice() {
		VisualPlacementCoordinateConverter converter = new VisualPlacementCoordinateConverter(1000, 500, 2, 4);
		converter.zoomCameraByScreenFactor(2, 500, 250);
		assertEquals(520, converter.worldToSceneX(10), 0.0001);
		assertEquals(540, converter.worldToScreenX(10), 0.0001);
		assertEquals(210, converter.worldToSceneY(10), 0.0001);
		assertEquals(170, converter.worldToScreenY(10), 0.0001);
	}

	@Test
	public void legacyVisualPlacementPreferenceSelectsLegacyActivity() {
		Context context = InstrumentationRegistry.getInstrumentation().getTargetContext();
		SharedPreferences preferences = PreferenceManager.getDefaultSharedPreferences(context);
		String key = VisualPlacementActivity.LEGACY_VISUAL_PLACEMENT_SETTING;
		boolean previousValue = preferences.getBoolean(key, false);
		try {
			assertTrue(preferences.edit().putBoolean(key, false).commit());
			assertEquals(VisualPlacementActivity.class, VisualPlacementActivity.getActivityClass(context));
			assertTrue(preferences.edit().putBoolean(key, true).commit());
			assertEquals(LegacyVisualPlacementActivity.class, VisualPlacementActivity.getActivityClass(context));
		} finally {
			preferences.edit().putBoolean(key, previousValue).apply();
		}
	}

	@Test
	public void visualPlacementGesturesSeparateObjectDragAndCameraPan() {
		VisualPlacementTouchListener listener = new VisualPlacementTouchListener();
		GestureRecorder recorder = new GestureRecorder();
		sendGesture(listener, recorder, gesture(MotionEvent.ACTION_DOWN, 0, 0, 0,
				new int[] {0}, new float[] {10}, new float[] {20}));
		sendGesture(listener, recorder, gesture(MotionEvent.ACTION_MOVE, 0, 0, 10,
				new int[] {0}, new float[] {30}, new float[] {50}));
		sendGesture(listener, recorder, gesture(MotionEvent.ACTION_UP, 0, 0, 20,
				new int[] {0}, new float[] {30}, new float[] {50}));
		assertEquals(20, recorder.dragX, 0.0001);
		assertEquals(30, recorder.dragY, 0.0001);
		assertEquals(0, recorder.placeCount);

		listener = new VisualPlacementTouchListener();
		recorder = new GestureRecorder();
		sendGesture(listener, recorder, gesture(MotionEvent.ACTION_DOWN, 0, 0, 0,
				new int[] {0}, new float[] {0}, new float[] {0}));
		sendGesture(listener, recorder, gesture(MotionEvent.ACTION_POINTER_DOWN, 1, 0, 10,
				new int[] {0, 1}, new float[] {0, 100}, new float[] {0, 100}));
		sendGesture(listener, recorder, gesture(MotionEvent.ACTION_MOVE, 0, 0, 20,
				new int[] {0, 1}, new float[] {20, 120}, new float[] {10, 110}));
		sendGesture(listener, recorder, gesture(MotionEvent.ACTION_POINTER_UP, 1, 0, 30,
				new int[] {0, 1}, new float[] {20, 120}, new float[] {10, 110}));
		sendGesture(listener, recorder, gesture(MotionEvent.ACTION_MOVE, 0, 0, 40,
				new int[] {0}, new float[] {30}, new float[] {40}));
		sendGesture(listener, recorder, gesture(MotionEvent.ACTION_UP, 0, 0, 50,
				new int[] {0}, new float[] {30}, new float[] {40}));
		assertEquals(20, recorder.panX, 0.0001);
		assertEquals(10, recorder.panY, 0.0001);
		assertEquals(10, recorder.dragX, 0.0001);
		assertEquals(30, recorder.dragY, 0.0001);
		assertEquals(0, recorder.placeCount);
	}

	@Test
	public void visualPlacementPinchZoomUsesBothPointers() {
		VisualPlacementTouchListener listener = new VisualPlacementTouchListener();
		GestureRecorder recorder = new GestureRecorder();
		sendGesture(listener, recorder, gesture(MotionEvent.ACTION_DOWN, 0, 0, 0,
				new int[] {0}, new float[] {100}, new float[] {100}));
		sendGesture(listener, recorder, gesture(MotionEvent.ACTION_POINTER_DOWN, 1, 0, 10,
				new int[] {0, 1}, new float[] {100, 200}, new float[] {100, 100}));
		sendGesture(listener, recorder, gesture(MotionEvent.ACTION_MOVE, 0, 0, 20,
				new int[] {0, 1}, new float[] {100, 300}, new float[] {100, 100}));
		sendGesture(listener, recorder, gesture(MotionEvent.ACTION_POINTER_UP, 1, 0, 30,
				new int[] {0, 1}, new float[] {100, 300}, new float[] {100, 100}));
		sendGesture(listener, recorder, gesture(MotionEvent.ACTION_UP, 0, 0, 40,
				new int[] {0}, new float[] {100}, new float[] {100}));
		assertEquals(2, recorder.zoomFactor, 0.0001);
		assertEquals(150, recorder.zoomFocusX, 0.0001);
		assertEquals(100, recorder.zoomFocusY, 0.0001);
		assertEquals(50, recorder.panX, 0.0001);
		assertEquals(0, recorder.panY, 0.0001);
	}

	@Test
	public void visualPlacementDoubleTapPlacesButDragDoesNotCountAsTap() {
		VisualPlacementTouchListener listener = new VisualPlacementTouchListener();
		GestureRecorder recorder = new GestureRecorder();
		sendGesture(listener, recorder, gesture(MotionEvent.ACTION_DOWN, 0, 0, 0,
				new int[] {0}, new float[] {50}, new float[] {60}));
		sendGesture(listener, recorder, gesture(MotionEvent.ACTION_UP, 0, 0, 100,
				new int[] {0}, new float[] {50}, new float[] {60}));
		sendGesture(listener, recorder, gesture(MotionEvent.ACTION_DOWN, 0, 200, 200,
				new int[] {0}, new float[] {50}, new float[] {60}));
		sendGesture(listener, recorder, gesture(MotionEvent.ACTION_UP, 0, 200, 250,
				new int[] {0}, new float[] {50}, new float[] {60}));
		assertEquals(1, recorder.placeCount);
		assertEquals(50, recorder.placeX, 0.0001);
		assertEquals(60, recorder.placeY, 0.0001);

		listener = new VisualPlacementTouchListener();
		recorder = new GestureRecorder();
		sendGesture(listener, recorder, gesture(MotionEvent.ACTION_DOWN, 0, 0, 0,
				new int[] {0}, new float[] {50}, new float[] {60}));
		sendGesture(listener, recorder, gesture(MotionEvent.ACTION_UP, 0, 0, 100,
				new int[] {0}, new float[] {50}, new float[] {60}));
		sendGesture(listener, recorder, gesture(MotionEvent.ACTION_DOWN, 0, 200, 200,
				new int[] {0}, new float[] {50}, new float[] {60}));
		sendGesture(listener, recorder, gesture(MotionEvent.ACTION_MOVE, 0, 200, 220,
				new int[] {0}, new float[] {150}, new float[] {160}));
		sendGesture(listener, recorder, gesture(MotionEvent.ACTION_UP, 0, 200, 240,
				new int[] {0}, new float[] {150}, new float[] {160}));
		sendGesture(listener, recorder, gesture(MotionEvent.ACTION_DOWN, 0, 250, 250,
				new int[] {0}, new float[] {150}, new float[] {160}));
		sendGesture(listener, recorder, gesture(MotionEvent.ACTION_UP, 0, 250, 260,
				new int[] {0}, new float[] {150}, new float[] {160}));
		assertEquals(0, recorder.placeCount);
	}

	private static MotionEvent gesture(int action, int actionIndex, long downTime, long eventTime,
			int[] ids, float[] xs, float[] ys) {
		MotionEvent.PointerProperties[] properties = new MotionEvent.PointerProperties[ids.length];
		MotionEvent.PointerCoords[] coordinates = new MotionEvent.PointerCoords[ids.length];
		for (int index = 0; index < ids.length; index++) {
			properties[index] = new MotionEvent.PointerProperties();
			properties[index].id = ids[index];
			properties[index].toolType = MotionEvent.TOOL_TYPE_FINGER;
			coordinates[index] = new MotionEvent.PointerCoords();
			coordinates[index].x = xs[index];
			coordinates[index].y = ys[index];
			coordinates[index].pressure = 1;
			coordinates[index].size = 1;
		}
		int maskedAction = action;
		if (action == MotionEvent.ACTION_POINTER_DOWN || action == MotionEvent.ACTION_POINTER_UP) {
			maskedAction |= actionIndex << MotionEvent.ACTION_POINTER_INDEX_SHIFT;
		}
		return MotionEvent.obtain(downTime, eventTime, maskedAction, ids.length, properties, coordinates,
				0, 0, 1, 1, 0, 0, 0, 0);
	}

	private static void sendGesture(VisualPlacementTouchListener listener, GestureRecorder recorder,
			MotionEvent event) {
		try {
			assertTrue(listener.onTouch(null, event, recorder));
		} finally {
			event.recycle();
		}
	}

	private static final class GestureRecorder implements CoordinateInterface {
		float dragX;
		float dragY;
		float panX;
		float panY;
		float placeX;
		float placeY;
		float zoomFactor = 1;
		float zoomFocusX;
		float zoomFocusY;
		int placeCount;

		@Override public void setXCoordinate(float xCoordinate) { }
		@Override public void setYCoordinate(float yCoordinate) { }
		@Override public void dragObjectBy(float deltaX, float deltaY) {
			dragX += deltaX;
			dragY += deltaY;
		}
		@Override public void panCameraBy(float deltaX, float deltaY) {
			panX += deltaX;
			panY += deltaY;
		}
		@Override public void placeObjectAt(float screenX, float screenY) {
			placeX = screenX;
			placeY = screenY;
			placeCount++;
		}
		@Override public void zoomCameraBy(float factor, float focusX, float focusY) {
			zoomFactor *= factor;
			zoomFocusX = focusX;
			zoomFocusY = focusY;
		}
	}

	private static File copyFixture(Context assetsContext, Context outputContext, String assetName)
			throws IOException {
		File output = new File(outputContext.getCacheDir(), assetName);
		try (InputStream input = assetsContext.getAssets().open(assetName);
				FileOutputStream stream = new FileOutputStream(output)) {
			byte[] buffer = new byte[8192];
			int count;
			while ((count = input.read(buffer)) != -1) {
				stream.write(buffer, 0, count);
			}
		}
		return output;
	}
}
