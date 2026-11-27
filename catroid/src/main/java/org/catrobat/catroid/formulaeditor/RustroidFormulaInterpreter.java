/*
 * Catroid: An on-device visual programming system for Android devices
 * Copyright (C) 2010-2026 The Catrobat Team
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU Affero General Public License as
 * published by the Free Software Foundation, either version 3 of the
 * License, or (at your option) any later version.
 */
package org.catrobat.catroid.formulaeditor;

import org.catrobat.catroid.rust.RustroidBridge;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.util.List;

/** Avalia somente fórmulas constantes; todo o restante permanece no Java. */
final class RustroidFormulaInterpreter {
	private RustroidFormulaInterpreter() {
	}

	static Object interpret(List<InternToken> tokens) {
		if (!RustroidBridge.isAvailable() || tokens == null || tokens.isEmpty()) {
			return null;
		}
		try {
			JSONArray serialized = new JSONArray();
			for (InternToken token : tokens) {
				if (!isConstantToken(token.getInternTokenType())) {
					return null;
				}
				JSONObject item = new JSONObject();
				item.put("type", token.getInternTokenType().name());
				item.put("value", token.getTokenStringValue());
				serialized.put(item);
			}
			JSONObject result = new JSONObject(RustroidBridge.evaluateTokens(serialized.toString()));
			if (!"ok".equals(result.optString("status"))) {
				return null;
			}
			switch (result.optString("type")) {
				case "number":
					return result.getDouble("value");
				case "string":
					return result.getString("value");
				default:
					return null;
			}
		} catch (JSONException exception) {
			return null;
		}
	}

	private static boolean isConstantToken(InternTokenType type) {
		switch (type) {
			case NUMBER:
			case STRING:
			case OPERATOR:
			case BRACKET_OPEN:
			case BRACKET_CLOSE:
			case PARSER_END_OF_FILE:
				return true;
			default:
				return false;
		}
	}
}
