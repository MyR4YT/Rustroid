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
package org.catrobat.catroid.content.bricks;

import org.catrobat.catroid.R;
import org.catrobat.catroid.content.Sprite;
import org.catrobat.catroid.content.actions.ScriptSequenceAction;
import org.catrobat.catroid.formulaeditor.Formula;

public class SetDictionaryValueBrick extends UserDictionaryBrick {
	private static final long serialVersionUID = 1L;

	public SetDictionaryValueBrick() {
		addAllowedBrickField(BrickField.DICTIONARY_KEY, R.id.brick_set_dictionary_value_key_edit_text);
		addAllowedBrickField(BrickField.DICTIONARY_VALUE, R.id.brick_set_dictionary_value_new_value_edit_text);
	}

	public SetDictionaryValueBrick(String key, String value) {
		this();
		setFormulaWithBrickField(BrickField.DICTIONARY_KEY, new Formula(key));
		setFormulaWithBrickField(BrickField.DICTIONARY_VALUE, new Formula(value));
	}

	@Override
	public int getViewResource() {
		return R.layout.brick_set_dictionary_value;
	}
	@Override
	protected int getSpinnerId() {
		return R.id.set_dictionary_value_spinner;
	}

	@Override
	public void addActionToSequence(Sprite sprite, ScriptSequenceAction sequence) {
		sequence.addAction(sprite.getActionFactory().createSetDictionaryValueAction(sprite, sequence,
				getFormulaWithBrickField(BrickField.DICTIONARY_KEY),
				getFormulaWithBrickField(BrickField.DICTIONARY_VALUE), userDictionary));
	}
}
