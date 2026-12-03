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

import android.content.Context;
import android.content.DialogInterface;
import android.view.View;

import org.catrobat.catroid.ProjectManager;
import org.catrobat.catroid.R;
import org.catrobat.catroid.common.Nameable;
import org.catrobat.catroid.content.Sprite;
import org.catrobat.catroid.content.bricks.brickspinner.BrickSpinner;
import org.catrobat.catroid.content.bricks.brickspinner.NewOption;
import org.catrobat.catroid.formulaeditor.UserDictionary;
import org.catrobat.catroid.ui.UiUtils;
import org.catrobat.catroid.ui.recyclerview.dialog.TextInputDialog;
import org.catrobat.catroid.ui.recyclerview.fragment.ScriptFragment;
import org.catrobat.catroid.utils.AddUserDictionaryDialog;

import java.util.ArrayList;
import java.util.List;

import androidx.annotation.IdRes;
import androidx.annotation.Nullable;
import androidx.appcompat.app.AppCompatActivity;

public abstract class UserDictionaryBrick extends FormulaBrick
		implements BrickSpinner.OnItemSelectedListener<UserDictionary> {
	protected UserDictionary userDictionary;
	private transient BrickSpinner<UserDictionary> spinner;

	public UserDictionary getUserDictionary() {
		return userDictionary;
	}
	public void setUserDictionary(UserDictionary userDictionary) {
		this.userDictionary = userDictionary;
	}

	@Override
	public Brick clone() throws CloneNotSupportedException {
		UserDictionaryBrick clone = (UserDictionaryBrick) super.clone();
		clone.spinner = null;
		return clone;
	}

	@IdRes
	protected abstract int getSpinnerId();

	@Override
	public View getView(Context context) {
		super.getView(context);
		Sprite sprite = ProjectManager.getInstance().getCurrentSprite();
		List<Nameable> items = new ArrayList<>();
		items.add(new NewOption(context.getString(R.string.new_option)));
		items.addAll(sprite.getUserDictionaries());
		items.addAll(ProjectManager.getInstance().getCurrentProject().getUserDictionaries());
		spinner = new BrickSpinner<>(getSpinnerId(), view, items);
		spinner.setOnItemSelectedListener(this);
		spinner.setSelection(userDictionary);
		return view;
	}

	@Override
	public void onNewOptionSelected(Integer spinnerId) {
		AppCompatActivity activity = UiUtils.getActivityFromView(view);
		if (activity == null) {
			return;
		}
		List<UserDictionary> projectDictionaries = ProjectManager.getInstance().getCurrentProject().getUserDictionaries();
		List<UserDictionary> spriteDictionaries = ProjectManager.getInstance().getCurrentSprite().getUserDictionaries();
		AddUserDictionaryDialog dialog = new AddUserDictionaryDialog(new TextInputDialog.Builder(activity), spinner);
		dialog.show(activity.getString(R.string.data_label), activity.getString(R.string.ok), new AddUserDictionaryDialog.Callback() {
			@Override public void onPositiveButton(DialogInterface dialogInterface, String textInput) {
				UserDictionary dictionary = new UserDictionary(textInput);
				dialog.addUserDictionary(dialogInterface, dictionary, projectDictionaries, spriteDictionaries);
				spinner.add(dictionary);
				spinner.setSelection(dictionary);
				ScriptFragment fragment = (ScriptFragment) activity.getSupportFragmentManager().findFragmentByTag(ScriptFragment.TAG);
				if (fragment != null) { fragment.notifyDataSetChanged(); }
			}
			@Override public void onNegativeButton() { spinner.setSelection(userDictionary); }
		});
	}

	@Override
	public void onEditOptionSelected(Integer spinnerId) {
	}
	@Override
	public void onStringOptionSelected(Integer spinnerId, String string) {
	}
	@Override
	public void onItemSelected(Integer spinnerId, @Nullable UserDictionary item) {
		userDictionary = item;
	}
}
