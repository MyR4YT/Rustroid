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
package org.catrobat.catroid.formulaeditor;

import java.io.Serializable;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.UUID;

public class UserDictionary implements Serializable, UserData<Map<String, Object>> {
	private static final long serialVersionUID = 1L;

	private String name;
	private UUID deviceDictionaryKey;
	private transient Map<String, Object> dictionary = new LinkedHashMap<>();

	public UserDictionary() {
		dictionary = new LinkedHashMap<>();
	}

	public UserDictionary(String name) {
		this();
		this.name = name;
		this.deviceDictionaryKey = UUID.randomUUID();
	}

	public UserDictionary(UserDictionary other) {
		this(other.name);
		this.dictionary.putAll(other.getValue());
	}

	@Override
	public String getName() {
		return name;
	}

	@Override
	public void setName(String name) {
		this.name = name;
	}

	@Override
	public Map<String, Object> getValue() {
		if (dictionary == null) {
			dictionary = new LinkedHashMap<>();
		}
		return dictionary;
	}

	@Override
	public void setValue(Map<String, Object> value) {
		this.dictionary = value == null ? new LinkedHashMap<>() : value;
	}

	public void setValueForKey(String key, Object value) {
		getValue().put(key, value);
	}

	public Object getValueForKey(String key) {
		return getValue().getOrDefault(key, "");
	}

	public void removeKey(String key) {
		getValue().remove(key);
	}

	public boolean containsKey(String key) {
		return getValue().containsKey(key);
	}

	public int size() {
		return getValue().size();
	}

	@Override
	public void reset() {
		getValue().clear();
	}

	@Override
	public UUID getDeviceKey() {
		return deviceDictionaryKey;
	}

	public void setDeviceDictionaryKey(UUID deviceDictionaryKey) {
		this.deviceDictionaryKey = deviceDictionaryKey;
	}

	@Override
	public boolean equals(Object obj) {
		return obj == this || obj != null && getClass() == obj.getClass()
				&& name.equals(((UserDictionary) obj).name);
	}

	@Override
	public int hashCode() {
		return name.hashCode();
	}
}
