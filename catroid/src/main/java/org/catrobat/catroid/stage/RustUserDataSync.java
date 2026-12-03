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

import org.catrobat.catroid.content.Project;
import org.catrobat.catroid.content.Scene;
import org.catrobat.catroid.content.Sprite;
import org.catrobat.catroid.formulaeditor.UserDictionary;
import org.catrobat.catroid.formulaeditor.UserList;
import org.catrobat.catroid.formulaeditor.UserVariable;
import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.Iterator;
import java.util.List;

/** Copia o estado final do runtime Rust para os objetos lidos pelo editor. */
public final class RustUserDataSync {
	private RustUserDataSync() {
	}

	public static void sync(Project project, JSONObject userData) {
		if (project == null || userData == null) {
			return;
		}
		syncVariables(userData.optJSONObject("globalVariables"), project.getUserVariables());
		syncLists(userData.optJSONObject("globalLists"), project.getUserLists());
		syncDictionaries(userData.optJSONObject("globalDictionaries"), project.getUserDictionaries());

		JSONObject scenes = userData.optJSONObject("scenes");
		if (scenes == null) {
			return;
		}
		Iterator<String> sceneNames = scenes.keys();
		while (sceneNames.hasNext()) {
			Scene scene = project.getSceneByName(sceneNames.next());
			if (scene == null) {
				continue;
			}
			JSONObject sceneData = scenes.optJSONObject(scene.getName());
			if (sceneData == null) {
				continue;
			}
			JSONObject spriteVariables = sceneData.optJSONObject("spriteVariables");
			JSONObject spriteLists = sceneData.optJSONObject("spriteLists");
			JSONObject spriteDictionaries = sceneData.optJSONObject("spriteDictionaries");
			for (Sprite sprite : scene.getSpriteList()) {
				if (spriteVariables != null) {
					syncVariables(spriteVariables.optJSONObject(sprite.getName()), sprite.getUserVariables());
				}
				if (spriteLists != null) {
					syncLists(spriteLists.optJSONObject(sprite.getName()), sprite.getUserLists());
				}
				if (spriteDictionaries != null) {
					syncDictionaries(spriteDictionaries.optJSONObject(sprite.getName()), sprite.getUserDictionaries());
				}
			}
		}
	}

	private static void syncVariables(JSONObject values, List<UserVariable> declarations) {
		if (values == null) {
			return;
		}
		for (UserVariable variable : declarations) {
			if (values.has(variable.getName())) {
				variable.setValue(javaValue(values.opt(variable.getName())));
			}
		}
	}

	private static void syncLists(JSONObject values, List<UserList> declarations) {
		if (values == null) {
			return;
		}
		for (UserList list : declarations) {
			JSONArray value = values.optJSONArray(list.getName());
			if (value != null) {
				list.setValue(javaList(value));
			}
		}
	}

	private static void syncDictionaries(JSONObject values, List<UserDictionary> declarations) {
		if (values == null) {
			return;
		}
		for (UserDictionary dictionary : declarations) {
			JSONObject entries = values.optJSONObject(dictionary.getName());
			if (entries == null) {
				continue;
			}
			dictionary.reset();
			Iterator<String> keys = entries.keys();
			while (keys.hasNext()) {
				String key = keys.next();
				dictionary.setValueForKey(key, javaValue(entries.opt(key)));
			}
		}
	}

	private static List<Object> javaList(JSONArray values) {
		List<Object> result = new ArrayList<>();
		for (int index = 0; index < values.length(); index++) {
			result.add(javaValue(values.opt(index)));
		}
		return result;
	}

	private static Object javaValue(Object value) {
		if (value == null || value == JSONObject.NULL) {
			return null;
		}
		if (value instanceof Number) {
			return ((Number) value).doubleValue();
		}
		if (value instanceof JSONArray) {
			return javaList((JSONArray) value);
		}
		return value;
	}
}
