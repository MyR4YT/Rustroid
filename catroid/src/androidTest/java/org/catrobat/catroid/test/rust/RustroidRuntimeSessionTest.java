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

import org.catrobat.catroid.rust.RustRuntimeSession;
import org.catrobat.catroid.rust.RustroidBridge;
import org.json.JSONObject;
import org.junit.Test;
import org.junit.runner.RunWith;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;

import androidx.test.ext.junit.runners.AndroidJUnit4;
import androidx.test.platform.app.InstrumentationRegistry;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertNotNull;
import static org.junit.Assert.assertTrue;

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
		} finally {
			session.close();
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
