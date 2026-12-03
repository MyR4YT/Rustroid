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
import android.view.View;

import org.catrobat.catroid.R;

/** A user-defined brick whose definition and body belong to the whole project. */
public class ProjectDefinedBrick extends UserDefinedBrick {
	private static final long serialVersionUID = 1L;

	public ProjectDefinedBrick() {
		super();
	}

	public ProjectDefinedBrick(UserDefinedBrick userDefinedBrick) {
		super(userDefinedBrick);
	}

	@Override
	public View getView(Context context) {
		View brickView = super.getView(context);
		brickView.findViewById(R.id.brick_user_brick).setBackgroundResource(R.drawable.brick_hotpink_2h);
		return brickView;
	}
}
